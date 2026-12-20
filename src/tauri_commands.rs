use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{Emitter, State};

use crate::actions::{
    compute_fingerprint, ActionCatalog, ActionPreview, ActionSpec, PreviewEngine, PreviewError,
    RecoveryMode, WindowsCapabilities,
};
use crate::db::{ActionEventRecord, ActionRecord, BackupRecord, Database, SessionRecord};
use crate::diagnostics::{
    evaluate_snapshot, DiagnosticsCollector, HealthReport, SystemMetricsCollector, SystemSnapshot,
    WindowsDiagnosticsCollector,
};
use crate::history::{reconcile_interrupted_sessions, ReconcileReport};
use crate::i18n::{lang_or_default, tr, tr_args};
use crate::lightener::{
    apply_setting_change, cleanup_to_recycle_bin, cleanup_via_quarantine,
    compute_optimization_metrics, debloat_appx_package, disable_startup_target,
    localized_tweaks_catalog, restore_appx_package, restore_quarantined_files,
    restore_startup_target, rollback_setting_change, scan_cleaner_categories, AppxCategory,
    AppxPackageEntry, CleanerCategoryScan, CleanupCategory, CleanupResult, OptimizationMetrics,
    PresetLevel, SettingsAdapter, StartupAdapter, StartupTarget, TweakCatalogItem, TweakRisk,
    WindowsAppxAdapter, WindowsSettingsAdapter, WindowsStartupAdapter,
};
use crate::paths::AppPaths;
use crate::recovery::{
    BackupManager, RollbackManager, RollbackOutcome, WindowsRestorePointProvider,
};
use crate::repair::{
    apply_dns_servers, flush_dns_cache, get_current_dns_servers, list_power_plans,
    list_system_restore_points, ping_dns_providers, preset_dns_providers, repair_network,
    repair_shell_and_cache, repair_windows_update, reset_dns_to_dhcp, rollback_windows_update,
    set_power_plan, DnsPingResult, DnsProvider, IntegrityContext, IntegrityTool, PowerPlanInfo,
    RepairProgress, RepairSummary, RestorePointEntry, SystemConnectivityProbe,
};
use crate::ui::preferences::{Language, Preferences};
use crate::windows::{is_elevated, relaunch_as_administrator, SystemCommandRunner};

pub struct AppState {
    pub paths: AppPaths,
    pub db: Arc<Database>,
    pub catalog: ActionCatalog,
    pub sys: Mutex<System>,
    pub disks: Mutex<Disks>,
}

impl AppState {
    pub fn initialize() -> Result<Self, String> {
        let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
        let db = Arc::new(Database::open(&paths.db_path).map_err(|e| e.to_string())?);
        let _ = reconcile_interrupted_sessions(&db);
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let disks = Disks::new_with_refreshed_list();
        Ok(Self {
            paths,
            db,
            catalog: ActionCatalog::new(),
            sys: Mutex::new(sys),
            disks: Mutex::new(disks),
        })
    }

    fn backup_manager(&self) -> BackupManager {
        BackupManager::new(
            self.paths.backups_dir.clone(),
            Box::new(WindowsRestorePointProvider),
        )
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfoDto {
    pub version: String,
    pub arch: String,
    pub elevated: bool,
    pub data_dir: String,
    pub capabilities: WindowsCapabilities,
    pub preferences: Preferences,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanResultDto {
    pub snapshot: SystemSnapshot,
    pub report: HealthReport,
}

#[derive(Debug, Clone, Serialize)]
pub struct LiveTelemetryDto {
    pub cpu_usage_percent: f32,
    pub logical_cores: usize,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_usage_percent: f32,
    pub disk_mount: String,
    pub disk_available_gb: f64,
    pub disk_free_percent: f32,
    pub process_count: usize,
}

#[tauri::command]
pub fn get_live_telemetry(state: State<'_, AppState>) -> Result<LiveTelemetryDto, String> {
    let mut sys = state
        .sys
        .lock()
        .map_err(|_| "mutex sistem teracuni".to_string())?;
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());

    let cpu_usage_percent = sys.global_cpu_usage();
    let logical_cores = sys.cpus().len().max(1);
    let ram_total_mb = sys.total_memory() / (1024 * 1024);
    let ram_used_mb = sys.used_memory() / (1024 * 1024);
    let ram_usage_percent = if ram_total_mb > 0 {
        (ram_used_mb as f32 / ram_total_mb as f32) * 100.0
    } else {
        0.0
    };
    let process_count = sys.processes().len();
    drop(sys);

    let mut disks = state
        .disks
        .lock()
        .map_err(|_| "mutex disk teracuni".to_string())?;
    disks.refresh(true);
    let (disk_mount, disk_available_gb, disk_free_percent) = disks
        .iter()
        .find(|d| d.total_space() > 0)
        .map(|d| {
            let total = d.total_space() as f64;
            let avail = d.available_space() as f64;
            (
                d.mount_point().to_string_lossy().to_string(),
                avail / 1_073_741_824.0,
                ((avail / total) * 100.0) as f32,
            )
        })
        .unwrap_or_else(|| ("C:\\".to_string(), 0.0, 0.0));

    Ok(LiveTelemetryDto {
        cpu_usage_percent,
        logical_cores,
        ram_used_mb,
        ram_total_mb,
        ram_usage_percent,
        disk_mount,
        disk_available_gb,
        disk_free_percent,
        process_count,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionActionDetailDto {
    pub action: ActionRecord,
    pub events: Vec<ActionEventRecord>,
    pub backups: Vec<BackupRecord>,
    pub can_direct_rollback: bool,
    pub recovery_mode: Option<RecoveryMode>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActionExecutionDto {
    pub session_id: i64,
    pub action_id: i64,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrityProgressPayload {
    pub progress: RepairProgress,
}

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> Result<AppInfoDto, String> {
    let preferences = Preferences::load(&state.paths.preferences_path);
    Ok(AppInfoDto {
        version: env!("CARGO_PKG_VERSION").to_string(),
        arch: std::env::consts::ARCH.to_string(),
        elevated: is_elevated(),
        data_dir: state.paths.root.to_string_lossy().to_string(),
        capabilities: WindowsCapabilities::detect_current(),
        preferences,
    })
}

#[tauri::command]
pub fn save_preferences(
    state: State<'_, AppState>,
    preferences: Preferences,
) -> Result<Preferences, String> {
    preferences
        .save(&state.paths.preferences_path)
        .map_err(|e| e.to_string())?;
    Ok(preferences)
}

#[tauri::command]
pub async fn scan_system(
    state: State<'_, AppState>,
    lang: Option<Language>,
    record_session: Option<bool>,
) -> Result<ScanResultDto, String> {
    let db = Arc::clone(&state.db);
    let lang = lang_or_default(lang);
    let record_session = record_session.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        let collector = WindowsDiagnosticsCollector;
        let snapshot = collector.collect().map_err(|e| e.to_string())?;
        let report = evaluate_snapshot(&snapshot, lang);
        if record_session {
            let summary_json = serde_json::json!({
                "score": report.score,
                "status": report.status_label,
                "findings": &report.findings,
                "recommendations": &report.recommendations,
                "ram_used_mb": snapshot.memory.used_mb,
                "ram_total_mb": snapshot.memory.total_mb,
                "startup_count": snapshot.startup_entries.len(),
                "uwp_count": snapshot.uwp_apps.len(),
                "os_version": &snapshot.os_version,
            })
            .to_string();
            if let Ok(sid) = db.create_session("scan", "running", "{}") {
                let _ = db.finish_session(sid, "succeeded", &summary_json);
            }
        }
        Ok(ScanResultDto { snapshot, report })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_action_catalog(state: State<'_, AppState>) -> Vec<ActionSpec> {
    state.catalog.all().to_vec()
}

fn require_elevated(lang: Language) -> Result<(), String> {
    if is_elevated() {
        Ok(())
    } else {
        Err(tr(lang, "err.admin_required"))
    }
}

fn map_preview_error(err: PreviewError, lang: Language) -> String {
    match err {
        PreviewError::Unsupported(reason) => {
            tr_args(lang, "err.preview_unsupported", &[("reason", &reason)])
        }
        PreviewError::TargetDrifted => tr(lang, "err.preview_drifted"),
    }
}

/// Registry Run entries come with an HKCU/HKLM location; everything else from the scan
/// is a file inside a Startup folder.
fn startup_target_from_input(hive_key: &str, name: &str, command: &str) -> StartupTarget {
    let upper = hive_key.trim().to_ascii_uppercase();
    if upper.starts_with("HKCU\\")
        || upper.starts_with("HKLM\\")
        || upper.starts_with("HKU\\")
        || upper.starts_with("HKCR\\")
        || upper.starts_with("HKEY_")
    {
        StartupTarget::RegistryRun {
            hive_key: hive_key.to_string(),
            name: name.to_string(),
            command: command.to_string(),
        }
    } else {
        let path = std::path::Path::new(hive_key).join(name);
        StartupTarget::StartupFolder {
            file_path: path.to_string_lossy().to_string(),
        }
    }
}

fn is_startup_folder_location(hive_key: &str) -> bool {
    let normalized = hive_key.replace('/', "\\").to_ascii_lowercase();
    normalized.contains("\\start menu\\programs\\startup")
}

/// Roots that the cleaner is allowed to touch. Any path outside these roots supplied by
/// the frontend is ignored so a compromised webview cannot recycle arbitrary files.
fn cleaner_allowed_roots() -> Vec<std::path::PathBuf> {
    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let temp = std::env::var("TEMP").unwrap_or_default();
    let program_data =
        std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_string());
    let mut roots = vec![
        std::path::PathBuf::from(&sys_root).join("Temp"),
        std::path::PathBuf::from(&sys_root).join("Prefetch"),
        std::path::PathBuf::from(&sys_root)
            .join("SoftwareDistribution")
            .join("Download"),
        std::path::PathBuf::from(&program_data)
            .join("Microsoft")
            .join("Windows")
            .join("WER"),
    ];
    if !temp.is_empty() {
        roots.push(std::path::PathBuf::from(temp));
    }
    if !local.is_empty() {
        roots.push(
            std::path::PathBuf::from(&local)
                .join("Microsoft")
                .join("Windows")
                .join("Explorer"),
        );
        roots.push(
            std::path::PathBuf::from(&local)
                .join("Microsoft")
                .join("Windows")
                .join("WER"),
        );
    }
    roots
}

fn is_allowed_cleaner_path(path: &std::path::Path, roots: &[std::path::PathBuf]) -> bool {
    let normalized = path
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    if normalized.contains("..") {
        return false;
    }
    roots.iter().any(|root| {
        let mut prefix = root
            .to_string_lossy()
            .replace('/', "\\")
            .to_ascii_lowercase();
        if !prefix.ends_with('\\') {
            prefix.push('\\');
        }
        normalized.starts_with(&prefix)
    })
}

#[tauri::command]
pub fn preview_action(
    state: State<'_, AppState>,
    action_key: String,
    target_summary: String,
    initial_state: String,
    expected_impact: String,
    lang: Option<Language>,
) -> Result<ActionPreview, String> {
    let lang = lang_or_default(lang);
    let spec = state
        .catalog
        .get(&action_key)
        .ok_or_else(|| tr_args(lang, "err.action_not_found", &[("key", &action_key)]))?;
    let caps = WindowsCapabilities::detect_current();
    PreviewEngine::build_preview(
        spec,
        &caps,
        target_summary,
        initial_state,
        expected_impact,
        lang,
    )
    .map_err(|err| map_preview_error(err, lang))
}

/// Builds a real dry-run preview for a single tweak using the live registry value, so the
/// fingerprint reflects the actual target state at preview time.
#[tauri::command]
pub fn preview_tweak(
    state: State<'_, AppState>,
    tweak_id: String,
    lang: Option<Language>,
) -> Result<ActionPreview, String> {
    let lang = lang_or_default(lang);
    let tweak = localized_tweaks_catalog(lang)
        .into_iter()
        .find(|t| t.id == tweak_id)
        .ok_or_else(|| tr_args(lang, "err.tweak_not_found", &[("id", &tweak_id)]))?;
    let spec = state.catalog.get("lightener.settings").ok_or_else(|| {
        tr_args(
            lang,
            "err.action_not_found",
            &[("key", "lightener.settings")],
        )
    })?;
    let current_state = WindowsSettingsAdapter
        .read_setting(&tweak.setting.reg_key, &tweak.setting.reg_value)
        .unwrap_or_default();
    let caps = WindowsCapabilities::detect_current();
    PreviewEngine::build_preview(
        spec,
        &caps,
        tweak.title.clone(),
        current_state,
        tweak.description.clone(),
        lang,
    )
    .map_err(|err| map_preview_error(err, lang))
}

/// Builds a dry-run preview for a startup item using its live enabled/disabled state.
#[tauri::command]
pub fn preview_startup_item(
    state: State<'_, AppState>,
    hive_key: String,
    name: String,
    command: String,
    lang: Option<Language>,
) -> Result<ActionPreview, String> {
    let lang = lang_or_default(lang);
    let spec = state.catalog.get("lightener.startup").ok_or_else(|| {
        tr_args(
            lang,
            "err.action_not_found",
            &[("key", "lightener.startup")],
        )
    })?;
    let target = startup_target_from_input(&hive_key, &name, &command);
    let enabled = WindowsStartupAdapter.is_enabled(&target).unwrap_or(true);
    let current_state = if enabled { "enabled" } else { "disabled" };
    let impact = tr_args(lang, "preview.startup_impact", &[("name", &name)]);
    let caps = WindowsCapabilities::detect_current();
    PreviewEngine::build_preview(spec, &caps, target.target_id(), current_state, impact, lang)
        .map_err(|err| map_preview_error(err, lang))
}

#[derive(Debug, Clone, Serialize)]
pub struct TweakItemDto {
    #[serde(flatten)]
    pub item: TweakCatalogItem,
    pub requires_admin: bool,
    pub supported: bool,
    pub unsupported_reason: Option<String>,
}

#[tauri::command]
pub async fn get_tweaks(lang: Option<Language>) -> Vec<TweakItemDto> {
    let lang = lang_or_default(lang);
    tauri::async_runtime::spawn_blocking(move || {
        let os_build = WindowsCapabilities::detect_current().os_build;
        localized_tweaks_catalog(lang)
            .into_iter()
            .map(|item| {
                let requires_admin = item
                    .setting
                    .reg_key
                    .to_ascii_uppercase()
                    .starts_with("HKLM\\");
                let supported = os_build >= item.min_windows_build;
                let unsupported_reason = if supported {
                    None
                } else {
                    Some(tr_args(
                        lang,
                        "tweak.unsupported_win11",
                        &[
                            ("min", &item.min_windows_build.to_string()),
                            ("build", &os_build.to_string()),
                        ],
                    ))
                };
                TweakItemDto {
                    item,
                    requires_admin,
                    supported,
                    unsupported_reason,
                }
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub fn relaunch_as_admin(app: tauri::AppHandle) -> Result<(), String> {
    relaunch_as_administrator().map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn restart_explorer(lang: Option<Language>) -> Result<String, String> {
    let lang = lang_or_default(lang);
    tauri::async_runtime::spawn_blocking(move || {
        let _ = std::process::Command::new("taskkill.exe")
            .args(["/F", "/IM", "explorer.exe"])
            .output();
        std::thread::sleep(std::time::Duration::from_millis(350));
        std::process::Command::new("cmd.exe")
            .args(["/C", "start", "", "explorer.exe"])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(tr(lang, "msg.explorer_restarted"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn apply_tweak_by_id(
    state: State<'_, AppState>,
    tweak_id: String,
    expected_fingerprint: Option<String>,
    lang: Option<Language>,
) -> Result<ActionExecutionDto, String> {
    let lang = lang_or_default(lang);
    let tweak = localized_tweaks_catalog(lang)
        .into_iter()
        .find(|t| t.id == tweak_id)
        .ok_or_else(|| tr_args(lang, "err.tweak_not_found", &[("id", &tweak_id)]))?;

    let os_build = WindowsCapabilities::detect_current().os_build;
    if os_build < tweak.min_windows_build {
        return Err(tr_args(
            lang,
            "err.tweak_win11_only",
            &[
                ("title", &tweak.title),
                ("min", &tweak.min_windows_build.to_string()),
                ("build", &os_build.to_string()),
            ],
        ));
    }

    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    tauri::async_runtime::spawn_blocking(move || {
        // Re-verify the live target state against the preview fingerprint before mutating.
        if let Some(expected) = expected_fingerprint.as_deref() {
            let current_state = WindowsSettingsAdapter
                .read_setting(&tweak.setting.reg_key, &tweak.setting.reg_value)
                .unwrap_or_default();
            let current_fp =
                compute_fingerprint("lightener.settings", &tweak.title, &current_state);
            if current_fp != expected {
                return Err(tr(lang, "err.preview_drifted"));
            }
        }

        let sid = db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        let adapter = WindowsSettingsAdapter;
        match apply_setting_change(&db, &bm, &adapter, sid, &tweak.setting) {
            Ok(aid) => {
                let _ = db.finish_session(
                    sid,
                    "succeeded",
                    &serde_json::json!({ "tweak_id": tweak.id }).to_string(),
                );
                Ok(ActionExecutionDto {
                    session_id: sid,
                    action_id: aid,
                    status: "succeeded".to_string(),
                    message: tr_args(lang, "msg.tweak_applied", &[("title", &tweak.title)]),
                })
            }
            Err(err) => {
                let _ = db.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }).to_string(),
                );
                Err(err.to_string())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Debug, Clone, Serialize)]
pub struct PresetBatchResultDto {
    pub preset: String,
    pub total: usize,
    pub applied: usize,
    pub failed: usize,
    pub skipped_admin: usize,
    pub messages: Vec<String>,
    pub metrics: OptimizationMetrics,
}

#[tauri::command]
pub async fn apply_preset_tweaks(
    state: State<'_, AppState>,
    preset: String,
    lang: Option<Language>,
) -> Result<PresetBatchResultDto, String> {
    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    let lang = lang_or_default(lang);
    tauri::async_runtime::spawn_blocking(move || {
        let os_build = WindowsCapabilities::detect_current().os_build;
        let targets: Vec<TweakCatalogItem> = localized_tweaks_catalog(lang)
            .into_iter()
            .filter(|t| os_build >= t.min_windows_build)
            .filter(|t| match preset.as_str() {
                "Safe" => matches!(t.risk, TweakRisk::Safe),
                "Balanced" => matches!(t.risk, TweakRisk::Safe | TweakRisk::Balanced),
                _ => true,
            })
            .collect();

        let total = targets.len();
        let elevated = is_elevated();
        let collector = SystemMetricsCollector;
        let before = collector.collect().map_err(|e| e.to_string())?;
        let sid = db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        let adapter = WindowsSettingsAdapter;

        let mut applied = 0usize;
        let mut failed = 0usize;
        let mut skipped_admin = 0usize;
        let mut messages = Vec::new();

        for tweak in targets {
            let needs_admin = tweak
                .setting
                .reg_key
                .to_ascii_uppercase()
                .starts_with("HKLM\\");
            if needs_admin && !elevated {
                skipped_admin += 1;
                messages.push(tr_args(
                    lang,
                    "msg.preset_skipped_admin",
                    &[("title", &tweak.title)],
                ));
                continue;
            }
            match apply_setting_change(&db, &bm, &adapter, sid, &tweak.setting) {
                Ok(_) => applied += 1,
                Err(err) => {
                    failed += 1;
                    messages.push(format!("{}: {err}", tweak.title));
                }
            }
        }

        // Measure the post-apply state so the session records truthful before/after metrics,
        // including when the delta is zero.
        let after = collector.collect().unwrap_or_else(|_| before.clone());
        let preset_level = match preset.as_str() {
            "Safe" => PresetLevel::Safe,
            "Balanced" => PresetLevel::Balanced,
            _ => PresetLevel::MaxPerformance,
        };
        let metrics = compute_optimization_metrics(
            preset_level,
            before.memory.used_mb,
            after.memory.used_mb,
            before.process_count,
            after.process_count,
            0,
        );

        let status = if failed == 0 {
            "succeeded"
        } else if applied > 0 {
            "partial_failed"
        } else {
            "failed"
        };
        let _ = db.finish_session(
            sid,
            status,
            &serde_json::json!({
                "preset": preset,
                "total": total,
                "applied": applied,
                "failed": failed,
                "skipped_admin": skipped_admin,
                "metrics": &metrics,
            })
            .to_string(),
        );

        Ok(PresetBatchResultDto {
            preset,
            total,
            applied,
            failed,
            skipped_admin,
            messages,
            metrics,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn disable_startup_item(
    state: State<'_, AppState>,
    hive_key: String,
    name: String,
    command: String,
    expected_fingerprint: Option<String>,
    lang: Option<Language>,
) -> Result<ActionExecutionDto, String> {
    let lang = lang_or_default(lang);
    let target = startup_target_from_input(&hive_key, &name, &command);
    if matches!(target, StartupTarget::StartupFolder { .. })
        && !is_startup_folder_location(&hive_key)
    {
        return Err(tr(lang, "err.invalid_startup_target"));
    }
    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(expected) = expected_fingerprint.as_deref() {
            let enabled = WindowsStartupAdapter.is_enabled(&target).unwrap_or(true);
            let current_state = if enabled { "enabled" } else { "disabled" };
            let current_fp =
                compute_fingerprint("lightener.startup", &target.target_id(), current_state);
            if current_fp != expected {
                return Err(tr(lang, "err.preview_drifted"));
            }
        }

        let sid = db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        match disable_startup_target(&db, &bm, &WindowsStartupAdapter, sid, &target) {
            Ok(aid) => {
                let _ = db.finish_session(sid, "succeeded", "{}");
                Ok(ActionExecutionDto {
                    session_id: sid,
                    action_id: aid,
                    status: "succeeded".to_string(),
                    message: tr_args(lang, "msg.startup_disabled", &[("name", &name)]),
                })
            }
            Err(err) => {
                let _ = db.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }).to_string(),
                );
                Err(err.to_string())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn debloat_uwp_app(
    state: State<'_, AppState>,
    name: String,
    package_full_name: String,
    category: AppxCategory,
    install_manifest_path: Option<String>,
    lang: Option<Language>,
) -> Result<ActionExecutionDto, String> {
    let lang = lang_or_default(lang);
    require_elevated(lang)?;
    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    tauri::async_runtime::spawn_blocking(move || {
        let sid = db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        let pkg = AppxPackageEntry {
            name: name.clone(),
            package_full_name,
            category,
            install_manifest_path,
        };
        match debloat_appx_package(&db, &bm, &WindowsAppxAdapter, sid, &pkg) {
            Ok(aid) => {
                let _ = db.finish_session(sid, "succeeded", "{}");
                Ok(ActionExecutionDto {
                    session_id: sid,
                    action_id: aid,
                    status: "succeeded".to_string(),
                    message: tr_args(lang, "msg.uwp_removed", &[("name", &name)]),
                })
            }
            Err(err) => {
                let _ = db.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }).to_string(),
                );
                Err(err.to_string())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn scan_cleaner() -> Result<Vec<CleanerCategoryScan>, String> {
    tauri::async_runtime::spawn_blocking(scan_cleaner_categories)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_cleaner_quarantine(
    state: State<'_, AppState>,
    category_id: String,
    files: Vec<String>,
) -> Result<CleanupResult, String> {
    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    let quarantine_dir = state.paths.quarantine_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let category = match category_id.as_str() {
            "temp" | "prefetch" | "recycle_bin" => CleanupCategory::TempFiles,
            "windows_update" => CleanupCategory::WindowsUpdateCache,
            "thumbnails" => CleanupCategory::BrowserAndShaderCache,
            _ => CleanupCategory::OldLogs,
        };
        let roots = cleaner_allowed_roots();
        let paths: Vec<PathBuf> = files
            .into_iter()
            .map(PathBuf::from)
            .filter(|p| is_allowed_cleaner_path(p, &roots))
            .collect();
        let sid = db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        match cleanup_via_quarantine(&db, &bm, &quarantine_dir, sid, category, &paths, 14) {
            Ok(res) => {
                let _ = db.finish_session(
                    sid,
                    "succeeded",
                    &serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string()),
                );
                Ok(res)
            }
            Err(err) => {
                let _ = db.finish_session(sid, "failed", "{}");
                Err(err.to_string())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn run_cleaner_recycle_bin(
    state: State<'_, AppState>,
    category_id: String,
    files: Vec<String>,
    lang: Option<Language>,
) -> Result<CleanupResult, String> {
    let lang = lang_or_default(lang);
    if category_id == "recycle_bin" {
        return Err(tr(lang, "err.recycle_bin_again"));
    }
    let db = Arc::clone(&state.db);
    tauri::async_runtime::spawn_blocking(move || {
        let category = match category_id.as_str() {
            "temp" | "prefetch" => CleanupCategory::TempFiles,
            "windows_update" => CleanupCategory::WindowsUpdateCache,
            "thumbnails" => CleanupCategory::BrowserAndShaderCache,
            _ => CleanupCategory::OldLogs,
        };
        let roots = cleaner_allowed_roots();
        let paths: Vec<PathBuf> = files
            .into_iter()
            .map(PathBuf::from)
            .filter(|p| is_allowed_cleaner_path(p, &roots))
            .collect();
        let sid = db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        match cleanup_to_recycle_bin(&db, sid, category, &paths) {
            Ok(res) => {
                let _ = db.finish_session(
                    sid,
                    "succeeded",
                    &serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string()),
                );
                Ok(res)
            }
            Err(err) => {
                let _ = db.finish_session(sid, "failed", "{}");
                Err(err.to_string())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn run_integrity_tool(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    tool_id: String,
    drive_letter: Option<String>,
    lang: Option<Language>,
) -> Result<RepairSummary, String> {
    let lang = lang_or_default(lang);
    require_elevated(lang)?;
    if let Some(drive) = drive_letter.as_deref() {
        let valid =
            drive.len() == 2 && drive.ends_with(':') && drive.as_bytes()[0].is_ascii_alphabetic();
        if !valid {
            return Err(tr_args(
                lang,
                "err.invalid_drive_letter",
                &[("drive", drive)],
            ));
        }
    }
    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    tauri::async_runtime::spawn_blocking(move || {
        let tool = match tool_id.as_str() {
            "sfc" => IntegrityTool::Sfc,
            "dism" => IntegrityTool::Dism,
            "chkdsk" => IntegrityTool::ChkdskReadOnly,
            _ => {
                return Err(tr_args(
                    lang,
                    "err.integrity_tool_unknown",
                    &[("tool", &tool_id)],
                ))
            }
        };
        let sid = db
            .create_session("repair", "running", "{}")
            .map_err(|e| e.to_string())?;
        let mut on_progress = |progress: &RepairProgress| {
            let _ = app.emit(
                "integrity-progress",
                IntegrityProgressPayload {
                    progress: progress.clone(),
                },
            );
        };
        let ctx = IntegrityContext {
            db: &db,
            backup_mgr: &bm,
            runner: &SystemCommandRunner,
            session_id: sid,
            lang,
        };
        match ctx.run_streaming(tool, drive_letter.as_deref(), "{}", &mut on_progress) {
            Ok(sum) => {
                let st = if sum.succeeded { "succeeded" } else { "failed" };
                let _ = db.finish_session(
                    sid,
                    st,
                    &serde_json::to_string(&sum).unwrap_or_else(|_| "{}".to_string()),
                );
                Ok(sum)
            }
            Err(err) => {
                let _ = db.finish_session(sid, "failed", "{}");
                Err(err.to_string())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn run_windows_update_repair(
    state: State<'_, AppState>,
    lang: Option<Language>,
) -> Result<ActionExecutionDto, String> {
    let lang = lang_or_default(lang);
    require_elevated(lang)?;
    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    tauri::async_runtime::spawn_blocking(move || {
        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        let sd = PathBuf::from(&sys_root).join("SoftwareDistribution");
        let cr = PathBuf::from(&sys_root).join("System32").join("catroot2");
        let sid = db
            .create_session("repair", "running", "{}")
            .map_err(|e| e.to_string())?;
        match repair_windows_update(&db, &bm, &SystemCommandRunner, sid, &sd, &cr) {
            Ok(res) => {
                let status = if res.reboot_required {
                    "waiting_reboot"
                } else if res.succeeded {
                    "succeeded"
                } else {
                    "failed"
                };
                let _ = db.finish_session(sid, status, "{}");
                let message = if status == "failed" {
                    tr(lang, "msg.wu_failed")
                } else {
                    tr_args(
                        lang,
                        "msg.wu_repaired",
                        &[("count", &res.renamed_dirs.len().to_string())],
                    )
                };
                Ok(ActionExecutionDto {
                    session_id: sid,
                    action_id: res.action_id,
                    status: status.to_string(),
                    message,
                })
            }
            Err(err) => {
                let _ = db.finish_session(sid, "failed", "{}");
                Err(err.to_string())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn run_network_repair(
    state: State<'_, AppState>,
    lang: Option<Language>,
) -> Result<ActionExecutionDto, String> {
    let lang = lang_or_default(lang);
    require_elevated(lang)?;
    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    tauri::async_runtime::spawn_blocking(move || {
        let sid = db
            .create_session("repair", "running", "{}")
            .map_err(|e| e.to_string())?;
        match repair_network(
            &db,
            &bm,
            &SystemCommandRunner,
            &SystemConnectivityProbe,
            sid,
            lang,
        ) {
            Ok(res) => {
                let all_steps_ok = res.dns_flushed && res.winsock_reset && res.tcpip_reset;
                let status = if res.reboot_required {
                    "waiting_reboot"
                } else if all_steps_ok {
                    "succeeded"
                } else {
                    "failed"
                };
                let _ = db.finish_session(sid, status, "{}");
                Ok(ActionExecutionDto {
                    session_id: sid,
                    action_id: res.action_id,
                    status: status.to_string(),
                    message: res.summary,
                })
            }
            Err(err) => {
                let _ = db.finish_session(sid, "failed", "{}");
                Err(err.to_string())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn run_shell_repair(
    state: State<'_, AppState>,
    repair_store: bool,
    lang: Option<Language>,
) -> Result<ActionExecutionDto, String> {
    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    let quarantine_dir = state.paths.quarantine_dir.clone();
    let lang = lang_or_default(lang);
    tauri::async_runtime::spawn_blocking(move || {
        let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
        let explorer_dir = PathBuf::from(local_app)
            .join("Microsoft")
            .join("Windows")
            .join("Explorer");
        let mut cache_files = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&explorer_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("iconcache_") || name.starts_with("thumbcache_") {
                    cache_files.push(entry.path());
                }
            }
        }
        let sid = db
            .create_session("repair", "running", "{}")
            .map_err(|e| e.to_string())?;
        match repair_shell_and_cache(
            &db,
            &bm,
            &SystemCommandRunner,
            &quarantine_dir,
            sid,
            &cache_files,
            repair_store,
        ) {
            Ok(res) => {
                let status = if res.explorer_restarted {
                    "succeeded"
                } else {
                    "failed"
                };
                let _ = db.finish_session(sid, status, "{}");
                let message = if res.explorer_restarted {
                    tr_args(
                        lang,
                        "msg.shell_repaired",
                        &[("count", &res.cache_files_quarantined.to_string())],
                    )
                } else {
                    tr(lang, "msg.shell_failed")
                };
                Ok(ActionExecutionDto {
                    session_id: sid,
                    action_id: res.action_id,
                    status: status.to_string(),
                    message,
                })
            }
            Err(err) => {
                let _ = db.finish_session(sid, "failed", "{}");
                Err(err.to_string())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_dns_presets() -> Vec<DnsProvider> {
    preset_dns_providers()
}

#[tauri::command]
pub async fn ping_dns() -> Result<Vec<DnsPingResult>, String> {
    tauri::async_runtime::spawn_blocking(ping_dns_providers)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_current_dns() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(|| get_current_dns_servers(&SystemCommandRunner))
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn flush_dns(lang: Option<Language>) -> Result<String, String> {
    let lang = lang_or_default(lang);
    tauri::async_runtime::spawn_blocking(move || {
        flush_dns_cache(&SystemCommandRunner, lang).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn apply_dns(
    primary: String,
    secondary: Option<String>,
    lang: Option<Language>,
) -> Result<String, String> {
    let lang = lang_or_default(lang);
    require_elevated(lang)?;
    tauri::async_runtime::spawn_blocking(move || {
        apply_dns_servers(&SystemCommandRunner, &primary, secondary.as_deref(), lang)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn reset_dns_dhcp(lang: Option<Language>) -> Result<String, String> {
    let lang = lang_or_default(lang);
    require_elevated(lang)?;
    tauri::async_runtime::spawn_blocking(move || {
        reset_dns_to_dhcp(&SystemCommandRunner, lang).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_power_plans() -> Vec<PowerPlanInfo> {
    tauri::async_runtime::spawn_blocking(|| list_power_plans(&SystemCommandRunner))
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn switch_power_plan(guid: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        set_power_plan(&SystemCommandRunner, &guid).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_restore_points() -> Vec<RestorePointEntry> {
    tauri::async_runtime::spawn_blocking(|| list_system_restore_points(&SystemCommandRunner))
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn create_system_restore_point(
    description: String,
    lang: Option<Language>,
) -> Result<String, String> {
    use crate::recovery::RestorePointProvider;
    require_elevated(lang_or_default(lang))?;
    tauri::async_runtime::spawn_blocking(move || {
        WindowsRestorePointProvider.create_restore_point(&description)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn list_history_sessions(state: State<'_, AppState>) -> Result<Vec<SessionRecord>, String> {
    state.db.list_sessions().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_session_details(
    state: State<'_, AppState>,
    session_id: i64,
) -> Result<Vec<SessionActionDetailDto>, String> {
    let actions = state
        .db
        .list_actions_for_session(session_id)
        .map_err(|e| e.to_string())?;
    let mut details = Vec::new();
    for action in actions {
        let events = state
            .db
            .list_events_for_action(action.id)
            .map_err(|e| e.to_string())?;
        let backups = state
            .db
            .list_backups_for_action(action.id)
            .map_err(|e| e.to_string())?;
        let catalog_key = match action.action_key.as_str() {
            "lightener.clean_temp"
            | "lightener.clean_wu_cache"
            | "lightener.clean_browser_shader"
            | "lightener.clean_old_logs" => "lightener.cleanup",
            other => other,
        };
        let recovery_mode = state.catalog.get(catalog_key).map(|s| s.recovery_mode);
        let can_direct_rollback = recovery_mode == Some(RecoveryMode::DirectRollback)
            && action.status == "succeeded"
            && backups.iter().any(|b| {
                b.kind != "restore_point" && b.kind != "recycle_bin" && b.status == "verified"
            });
        details.push(SessionActionDetailDto {
            action,
            events,
            backups,
            can_direct_rollback,
            recovery_mode,
        });
    }
    Ok(details)
}

#[tauri::command]
pub fn reconcile_history(state: State<'_, AppState>) -> Result<ReconcileReport, String> {
    reconcile_interrupted_sessions(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn rollback_history_action(
    state: State<'_, AppState>,
    action_id: i64,
    lang: Option<Language>,
) -> Result<String, String> {
    let lang = lang_or_default(lang);
    let db = Arc::clone(&state.db);
    let bm = state.backup_manager();
    tauri::async_runtime::spawn_blocking(move || {
        let action = db
            .get_action(action_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| {
                tr_args(
                    lang,
                    "err.action_id_not_found",
                    &[("id", &action_id.to_string())],
                )
            })?;
        let catalog = ActionCatalog::new();

        match action.action_key.as_str() {
            "lightener.cleanup"
            | "lightener.clean_temp"
            | "lightener.clean_wu_cache"
            | "lightener.clean_browser_shader"
            | "lightener.clean_old_logs"
            | "repair.shell" => {
                let count =
                    restore_quarantined_files(&db, &bm, action_id).map_err(|e| e.to_string())?;
                Ok(tr_args(
                    lang,
                    "msg.files_restored",
                    &[("count", &count.to_string())],
                ))
            }
            "lightener.startup" => {
                let outcome = restore_startup_target(&db, &bm, &WindowsStartupAdapter, action_id)
                    .map_err(|e| e.to_string())?;
                Ok(format_rollback_outcome(outcome, lang))
            }
            "lightener.settings" | "lightener.tweaks" => {
                let outcome = rollback_setting_change(&db, &bm, &WindowsSettingsAdapter, action_id)
                    .map_err(|e| e.to_string())?;
                Ok(format_rollback_outcome(outcome, lang))
            }
            "lightener.appx" => {
                restore_appx_package(&db, &bm, &WindowsAppxAdapter, action_id)
                    .map_err(|e| e.to_string())?;
                Ok(tr(lang, "msg.uwp_reinstalled"))
            }
            "repair.windows_update" => {
                let count =
                    rollback_windows_update(&db, &bm, action_id).map_err(|e| e.to_string())?;
                Ok(tr_args(
                    lang,
                    "msg.wu_rollback_done",
                    &[("count", &count.to_string())],
                ))
            }
            _ => {
                let spec = catalog.get(&action.action_key).ok_or_else(|| {
                    tr_args(lang, "err.action_not_found", &[("key", &action.action_key)])
                })?;
                if spec.recovery_mode != RecoveryMode::WindowsRecoveryGuided {
                    // Never pretend a direct rollback succeeded when no applier exists.
                    return Err(tr_args(
                        lang,
                        "err.rollback_unsupported",
                        &[("key", &action.action_key)],
                    ));
                }
                struct GuidedOnly;
                impl crate::recovery::RollbackApplier for GuidedOnly {
                    fn current_state(&self, _: &str) -> Result<String, String> {
                        Ok(String::new())
                    }
                    fn apply_restore(
                        &self,
                        _: &crate::recovery::BackupArtifact,
                    ) -> Result<(), String> {
                        Ok(())
                    }
                }
                let rm = RollbackManager::new(&bm, &catalog);
                let outcome = rm
                    .recover_action(&db, action_id, &GuidedOnly)
                    .map_err(|e| e.to_string())?;
                Ok(format_rollback_outcome(outcome, lang))
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn format_rollback_outcome(outcome: RollbackOutcome, lang: Language) -> String {
    match outcome {
        RollbackOutcome::RolledBack {
            restored_target, ..
        } => tr_args(
            lang,
            "msg.rollback_restored",
            &[("target", &restored_target)],
        ),
        RollbackOutcome::ConflictDetected { reason, .. } => reason,
        RollbackOutcome::GuidedWindowsRecovery(guide) => tr_args(
            lang,
            "msg.guided_recovery",
            &[("scope", &guide.scope), ("steps", &guide.steps.join(" | "))],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaner_path_guard_only_allows_known_roots() {
        let roots = vec![
            std::path::PathBuf::from(r"C:/Windows/Temp"),
            std::path::PathBuf::from(r"C:/Windows/Prefetch"),
        ];
        assert!(is_allowed_cleaner_path(
            std::path::Path::new(r"C:/Windows/Temp/app.tmp"),
            &roots
        ));
        assert!(is_allowed_cleaner_path(
            std::path::Path::new(r"c:/windows/prefetch/layout.ini"),
            &roots
        ));
        assert!(!is_allowed_cleaner_path(
            std::path::Path::new(r"C:/Users/Nuel/Documents/important.docx"),
            &roots
        ));
        assert!(!is_allowed_cleaner_path(
            std::path::Path::new(r"C:/Windows/Temp/../System32/drivers/etc/hosts"),
            &roots
        ));
    }

    #[test]
    fn startup_folder_location_is_detected_and_registry_keys_are_ignored() {
        assert!(is_startup_folder_location(
            r"C:/Users/Nuel/AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Startup"
        ));
        assert!(!is_startup_folder_location(
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run"
        ));
        assert!(!is_startup_folder_location(r"C:/Users/Nuel/Documents"));
    }
}
