use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use enteng_rs::actions::{
    validate_capability, ActionCatalog, BackupKind, PreviewEngine, PreviewError, RecoveryMode,
    TargetArch, WindowsCapabilities,
};
use enteng_rs::db::Database;
use enteng_rs::diagnostics::{
    evaluate_snapshot, CpuMetrics, DiagnosticsCollector, DiagnosticsError, DiskMetrics,
    MemoryMetrics, SystemSnapshot,
};
use enteng_rs::history::reconcile_interrupted_sessions;
use enteng_rs::i18n::try_tr;
use enteng_rs::lightener::{run_preset_with_metrics, PresetLevel};
use enteng_rs::paths::AppPaths;
use enteng_rs::recovery::{
    BackupArtifact, BackupError, BackupManager, BackupSpec, RestorePointProvider, RollbackApplier,
    RollbackManager, RollbackOutcome,
};
use enteng_rs::repair::{IntegrityContext, IntegrityTool, RepairError, RepairProgress};
use enteng_rs::ui::preferences::Language;
use enteng_rs::windows::{
    CommandOutput, CommandRunner, ElevatedLauncher, ElevationError, ParameterValidator,
    ValidatedActionRequest,
};

struct OkRp;
impl RestorePointProvider for OkRp {
    fn create_restore_point(&self, _: &str) -> Result<String, String> {
        Ok("RP-REL-01".to_string())
    }
}

struct FailingRp;
impl RestorePointProvider for FailingRp {
    fn create_restore_point(&self, _: &str) -> Result<String, String> {
        Err("Restore point gagal".to_string())
    }
}

#[test]
fn release_compatibility_x64_arm64_and_rejection_reasons() {
    let catalog = ActionCatalog::new();
    let sfc = catalog.get("repair.sfc").unwrap();

    for arch in [TargetArch::X64, TargetArch::Arm64] {
        let caps = WindowsCapabilities {
            os_build: 18362,
            is_64bit: true,
            arch,
            available_tools: vec!["sfc.exe".to_string()],
        };
        let res = validate_capability(sfc, &caps, Language::Id);
        assert!(
            res.supported,
            "arch {arch:?} on Win10 1903+ should be supported"
        );
    }

    let unsupported_build = WindowsCapabilities {
        os_build: 17763,
        is_64bit: true,
        arch: TargetArch::X64,
        available_tools: vec!["sfc.exe".to_string()],
    };
    let res = validate_capability(sfc, &unsupported_build, Language::Id);
    assert!(!res.supported);
    assert!(res.reason.is_some());
}

#[test]
fn release_startup_initialization_under_1_second() {
    let dir = tempfile::tempdir().unwrap();
    let start = Instant::now();
    let paths = AppPaths::from_root(dir.path()).unwrap();
    let db = Database::open(&paths.db_path).unwrap();
    let _ = reconcile_interrupted_sessions(&db).unwrap();
    let _catalog = ActionCatalog::new();
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_secs_f64() < 1.0,
        "inisialisasi inti melebihi 1 detik: {elapsed:?}"
    );
}

#[test]
fn release_pre_mutation_guards_uac_backup_and_drift() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("enteng.db")).unwrap();
    let catalog = ActionCatalog::new();
    let caps = WindowsCapabilities {
        os_build: 22631,
        is_64bit: true,
        arch: TargetArch::X64,
        available_tools: vec!["sfc.exe".to_string(), "reg.exe".to_string()],
    };

    // 1. Dry-run preview + target drift blocks execution
    let startup_spec = catalog.get("lightener.startup").unwrap();
    let preview = PreviewEngine::build_preview(
        startup_spec,
        &caps,
        "HKCU\\Run\\Demo",
        "enabled",
        "Nonaktifkan Demo",
        Language::Id,
    )
    .unwrap();
    assert_eq!(
        PreviewEngine::reverify_before_execute(&preview, "disabled_by_user").unwrap_err(),
        PreviewError::TargetDrifted
    );

    // 2. UAC denial blocks execution
    struct DenyUac;
    impl ElevatedLauncher for DenyUac {
        fn launch_elevated(
            &self,
            req: &ValidatedActionRequest,
        ) -> Result<CommandOutput, ElevationError> {
            ParameterValidator::validate(req)?;
            Err(ElevationError::UacDenied)
        }
    }
    let req = ValidatedActionRequest {
        action_key: "repair.sfc".to_string(),
        executable: "sfc.exe".to_string(),
        args: vec!["/scannow".to_string()],
    };
    assert_eq!(
        DenyUac.launch_elevated(&req).unwrap_err(),
        ElevationError::UacDenied
    );

    // 3. Mandatory backup failure blocks repair execution
    struct NeverRun;
    impl CommandRunner for NeverRun {
        fn run(&self, _: &str, _: &[String]) -> Result<CommandOutput, ElevationError> {
            panic!("CommandRunner tidak boleh dipanggil saat cadangan wajib gagal!");
        }
    }
    let failing_bm = BackupManager::new(dir.path().join("backups"), Box::new(FailingRp));
    let sid = db.create_session("repair", "running", "{}").unwrap();
    let err = IntegrityContext {
        db: &db,
        backup_mgr: &failing_bm,
        runner: &NeverRun,
        session_id: sid,
        lang: Language::Id,
    }
    .run(IntegrityTool::Sfc, None, "{}")
    .unwrap_err();
    assert!(matches!(
        err,
        RepairError::Backup(BackupError::MandatoryBackupFailed(_))
    ));
}

#[test]
fn release_repair_center_and_recovery_contracts() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("enteng.db")).unwrap();
    let bm = BackupManager::new(dir.path().join("backups"), Box::new(OkRp));
    let catalog = ActionCatalog::new();

    // 100% of mutating actions declare backup + recovery contract
    for spec in catalog.all() {
        if spec.mutates_system {
            assert!(!spec.required_backups.is_empty());
        }
    }

    struct MockRepairRunner;
    impl CommandRunner for MockRepairRunner {
        fn run(&self, exe: &str, _args: &[String]) -> Result<CommandOutput, ElevationError> {
            let stdout = match exe {
                "sfc.exe" => "Beginning system scan.\nVerification 100% complete.\nWindows Resource Protection did not find any integrity violations.",
                "DISM.exe" => "[==========================100.0%==========================]\nThe restore operation completed successfully.",
                _ => "Windows has scanned the file system and found no problems.",
            };
            Ok(CommandOutput {
                exit_code: 0,
                stdout: stdout.to_string(),
                stderr: String::new(),
            })
        }
    }

    let sid = db.create_session("repair", "running", "{}").unwrap();
    let ctx = IntegrityContext {
        db: &db,
        backup_mgr: &bm,
        runner: &MockRepairRunner,
        session_id: sid,
        lang: Language::Id,
    };
    let sfc_sum = ctx.run(IntegrityTool::Sfc, None, "{}").unwrap();
    let dism_sum = ctx.run(IntegrityTool::Dism, None, "{}").unwrap();
    let chkdsk_sum = ctx
        .run(IntegrityTool::ChkdskReadOnly, Some("C:"), "{}")
        .unwrap();

    assert!(sfc_sum.succeeded);
    assert!(dism_sum.succeeded);
    assert!(chkdsk_sum.succeeded);
    assert!(sfc_sum
        .progress_events
        .iter()
        .any(|p| matches!(p, RepairProgress::Percentage { .. })));
    assert!(chkdsk_sum
        .progress_events
        .iter()
        .any(|p| matches!(p, RepairProgress::Activity { .. })));

    // Guided recovery for SFC
    struct DummyApplier;
    impl RollbackApplier for DummyApplier {
        fn current_state(&self, _: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn apply_restore(&self, _: &BackupArtifact) -> Result<(), String> {
            Ok(())
        }
    }
    let rm = RollbackManager::new(&bm, &catalog);
    let guide_out = rm
        .recover_action(&db, sfc_sum.action_id, &DummyApplier)
        .unwrap();
    assert!(matches!(
        guide_out,
        RollbackOutcome::GuidedWindowsRecovery(_)
    ));

    // Direct rollback + conflict detection
    let sid2 = db.create_session("lightener", "succeeded", "{}").unwrap();
    let aid2 = db
        .insert_action(sid2, "lightener.startup", "succeeded", "{}")
        .unwrap();
    bm.ensure_mandatory_backups(
        &db,
        aid2,
        &[BackupKind::Registry],
        &BackupSpec {
            action_key: "lightener.startup",
            target: "HKCU\\Run\\X",
            payload: "enabled",
            expected_post_state: Some("disabled"),
        },
    )
    .unwrap();

    struct StatefulApplier(Mutex<String>);
    impl RollbackApplier for StatefulApplier {
        fn current_state(&self, _: &str) -> Result<String, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn apply_restore(&self, a: &BackupArtifact) -> Result<(), String> {
            *self.0.lock().unwrap() = a.payload.clone();
            Ok(())
        }
    }

    let ok_applier = StatefulApplier(Mutex::new("disabled".to_string()));
    assert!(matches!(
        rm.recover_action(&db, aid2, &ok_applier).unwrap(),
        RollbackOutcome::RolledBack { .. }
    ));
    assert_eq!(*ok_applier.0.lock().unwrap(), "enabled");
    assert_eq!(
        catalog.get("lightener.startup").unwrap().recovery_mode,
        RecoveryMode::DirectRollback
    );
}

#[test]
fn release_interruption_reconciliation_and_zero_delta_metrics() {
    let db = Database::open_in_memory().unwrap();
    let sid = db.create_session("repair", "running", "{}").unwrap();
    let a_ok = db
        .insert_action(sid, "repair.sfc", "succeeded", "{}")
        .unwrap();
    let a_crash = db
        .insert_action(sid, "repair.dism", "running", "{}")
        .unwrap();
    let a_reboot = db
        .insert_action(sid, "repair.network", "waiting_reboot", "{}")
        .unwrap();

    let rec = reconcile_interrupted_sessions(&db).unwrap();
    assert_eq!(rec.actions_marked_unverified, 1);
    assert_eq!(db.get_action(a_ok).unwrap().unwrap().status, "succeeded");
    assert_eq!(
        db.get_action(a_crash).unwrap().unwrap().status,
        "unverified"
    );
    assert_eq!(
        db.get_action(a_reboot).unwrap().unwrap().status,
        "waiting_reboot"
    );

    // Zero-delta optimization metrics never claim improvement
    struct FixedCollector(AtomicUsize);
    impl DiagnosticsCollector for FixedCollector {
        fn collect(&self) -> Result<SystemSnapshot, DiagnosticsError> {
            let _ = self.0.fetch_add(1, Ordering::SeqCst);
            Ok(SystemSnapshot {
                collected_at: chrono::Utc::now(),
                os_version: "Windows 11".to_string(),
                cpu: CpuMetrics {
                    usage_percent: 5.0,
                    logical_cores: 4,
                    brand: "CPU".to_string(),
                },
                memory: MemoryMetrics {
                    total_mb: 8192,
                    used_mb: 4000,
                    available_mb: 4192,
                    usage_percent: 48.8,
                },
                disks: vec![DiskMetrics {
                    mount_point: "C:\\".to_string(),
                    total_gb: 256.0,
                    available_gb: 150.0,
                    free_percent: 58.6,
                }],
                process_count: 80,
                startup_entries: Vec::new(),
                uwp_apps: Vec::new(),
                issue_hints: Vec::new(),
            })
        }
    }

    let col = FixedCollector(AtomicUsize::new(0));
    let snap = col.collect().unwrap();
    assert_eq!(evaluate_snapshot(&snap, Language::Id).score, 100);

    let (_psid, metrics) =
        run_preset_with_metrics(&db, &col, PresetLevel::Safe, |_| Ok(0)).unwrap();
    assert!(!metrics.improvement_detected);
    assert!(metrics.summary_text.contains("nihil"));

    // Backend message catalog parity check (ID and EN must both define every key).
    for key in [
        "err.admin_required",
        "err.preview_drifted",
        "err.rollback_unsupported",
        "msg.tweak_applied",
        "msg.wu_failed",
        "msg.wu_rollback_done",
        "net.summary_failed",
        "preview.startup_impact",
    ] {
        assert!(try_tr(Language::Id, key).is_some(), "missing ID key {key}");
        assert!(try_tr(Language::En, key).is_some(), "missing EN key {key}");
    }
}
