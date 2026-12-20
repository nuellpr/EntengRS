use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::actions::ActionCatalog;
use crate::actions::BackupKind;
use crate::db::{Database, DbError};
use crate::recovery::{
    BackupArtifact, BackupError, BackupManager, BackupSpec, RollbackApplier, RollbackError,
    RollbackManager, RollbackOutcome,
};

#[derive(Debug, Error)]
pub enum StartupError {
    #[error("kesalahan target startup: {0}")]
    Target(String),
    #[error("kesalahan cadangan: {0}")]
    Backup(#[from] BackupError),
    #[error("kesalahan rollback: {0}")]
    Rollback(#[from] RollbackError),
    #[error("kesalahan database: {0}")]
    Db(#[from] DbError),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum StartupTarget {
    RegistryRun {
        hive_key: String,
        name: String,
        command: String,
    },
    ScheduledTask {
        task_path: String,
    },
    /// Shortcut or executable living in a Startup folder (user or common). Disabling
    /// renames the file in place with a `.enteng-disabled` suffix so it can be restored.
    StartupFolder {
        file_path: String,
    },
}

impl StartupTarget {
    pub fn target_id(&self) -> String {
        match self {
            StartupTarget::RegistryRun { hive_key, name, .. } => format!("{hive_key}\\{name}"),
            StartupTarget::ScheduledTask { task_path } => format!("task:{task_path}"),
            StartupTarget::StartupFolder { file_path } => format!("file:{file_path}"),
        }
    }
}

fn disabled_startup_path(path: &str) -> String {
    format!("{path}.enteng-disabled")
}

pub trait StartupAdapter: Send + Sync {
    fn is_enabled(&self, target: &StartupTarget) -> Result<bool, String>;
    fn set_enabled(&self, target: &StartupTarget, enabled: bool) -> Result<(), String>;
}

#[derive(Debug, Default, Clone)]
pub struct WindowsStartupAdapter;

impl StartupAdapter for WindowsStartupAdapter {
    fn is_enabled(&self, target: &StartupTarget) -> Result<bool, String> {
        match target {
            StartupTarget::RegistryRun { hive_key, name, .. } => {
                let out = std::process::Command::new("reg.exe")
                    .args(["query", hive_key, "/v", name])
                    .output()
                    .map_err(|e| e.to_string())?;
                Ok(out.status.success())
            }
            StartupTarget::ScheduledTask { task_path } => {
                let out = std::process::Command::new("schtasks.exe")
                    .args(["/Query", "/TN", task_path])
                    .output()
                    .map_err(|e| e.to_string())?;
                Ok(out.status.success())
            }
            StartupTarget::StartupFolder { file_path } => {
                Ok(std::path::Path::new(file_path).is_file())
            }
        }
    }

    fn set_enabled(&self, target: &StartupTarget, enabled: bool) -> Result<(), String> {
        match target {
            StartupTarget::RegistryRun {
                hive_key,
                name,
                command,
            } => {
                let args = if enabled {
                    vec![
                        "add".to_string(),
                        hive_key.clone(),
                        "/v".to_string(),
                        name.clone(),
                        "/t".to_string(),
                        "REG_SZ".to_string(),
                        "/d".to_string(),
                        command.clone(),
                        "/f".to_string(),
                    ]
                } else {
                    vec![
                        "delete".to_string(),
                        hive_key.clone(),
                        "/v".to_string(),
                        name.clone(),
                        "/f".to_string(),
                    ]
                };

                let needs_admin = hive_key.trim().to_ascii_uppercase().starts_with("HKLM\\");
                if needs_admin && !crate::windows::is_elevated() {
                    use crate::windows::{
                        ElevatedLauncher, ValidatedActionRequest, WindowsElevatedLauncher,
                    };
                    let req = ValidatedActionRequest {
                        action_key: "lightener.startup".to_string(),
                        executable: "reg.exe".to_string(),
                        args,
                    };
                    let out = WindowsElevatedLauncher
                        .launch_elevated(&req)
                        .map_err(|e| format!("{e}. Jalankan EntengRS sebagai Administrator untuk mengubah startup HKLM."))?;
                    if out.exit_code != 0 {
                        return Err(format!(
                            "reg.exe gagal dijalankan sebagai Administrator (kode {}).",
                            out.exit_code
                        ));
                    }
                    return Ok(());
                }

                let out = std::process::Command::new("reg.exe")
                    .args(&args)
                    .output()
                    .map_err(|e| e.to_string())?;
                if out.status.success() {
                    Ok(())
                } else {
                    Err(String::from_utf8_lossy(&out.stderr).to_string())
                }
            }
            StartupTarget::ScheduledTask { task_path } => {
                let flag = if enabled { "/Enable" } else { "/Disable" };
                let out = std::process::Command::new("schtasks.exe")
                    .args(["/Change", "/TN", task_path, flag])
                    .output()
                    .map_err(|e| e.to_string())?;
                if out.status.success() {
                    Ok(())
                } else {
                    Err(String::from_utf8_lossy(&out.stderr).to_string())
                }
            }
            StartupTarget::StartupFolder { file_path } => {
                let active = std::path::Path::new(file_path);
                let disabled = std::path::PathBuf::from(disabled_startup_path(file_path));
                if enabled {
                    if active.exists() {
                        return Ok(());
                    }
                    if disabled.exists() {
                        std::fs::rename(&disabled, active).map_err(|e| {
                            format!("gagal memulihkan file startup '{}': {e}", active.display())
                        })?;
                        return Ok(());
                    }
                    return Err(format!(
                        "file startup tidak ditemukan: {}",
                        active.display()
                    ));
                }
                if !active.exists() {
                    // Already disabled or removed externally.
                    return Ok(());
                }
                if disabled.exists() {
                    return Err(format!(
                        "file startup nonaktif sudah ada: {}",
                        disabled.display()
                    ));
                }
                std::fs::rename(active, &disabled).map_err(|e| {
                    format!(
                        "gagal menonaktifkan file startup '{}' (butuh Administrator bila di folder Startup bersama): {e}",
                        active.display()
                    )
                })
            }
        }
    }
}

pub fn disable_startup_target(
    db: &Database,
    backup_mgr: &BackupManager,
    adapter: &dyn StartupAdapter,
    session_id: i64,
    target: &StartupTarget,
) -> Result<i64, StartupError> {
    let target_id = target.target_id();
    let payload = serde_json::to_string(target).map_err(|e| StartupError::Target(e.to_string()))?;
    let action_id = db.record_action_start_tx(
        session_id,
        "lightener.startup",
        &payload,
        &format!("Menonaktifkan startup/tugas: {target_id}"),
    )?;

    let outcome: Result<(), StartupError> = (|| {
        backup_mgr.ensure_mandatory_backups(
            db,
            action_id,
            &[BackupKind::Registry, BackupKind::Config],
            &BackupSpec {
                action_key: "lightener.startup",
                target: &target_id,
                payload: &payload,
                expected_post_state: Some("disabled"),
            },
        )?;
        adapter
            .set_enabled(target, false)
            .map_err(StartupError::Target)?;
        Ok(())
    })();

    match outcome {
        Ok(()) => {
            db.update_action_status(action_id, "succeeded", Some(r#"{"state":"disabled"}"#))?;
            db.append_event(
                action_id,
                "info",
                &format!("Target '{target_id}' dinonaktifkan"),
            )?;
            Ok(action_id)
        }
        Err(err) => {
            let error_json = serde_json::json!({ "error": err.to_string() }).to_string();
            let _ = db.update_action_status(action_id, "failed", Some(&error_json));
            let _ = db.append_event(action_id, "error", &err.to_string());
            Err(err)
        }
    }
}

pub fn restore_startup_target(
    db: &Database,
    backup_mgr: &BackupManager,
    adapter: &dyn StartupAdapter,
    action_id: i64,
) -> Result<RollbackOutcome, StartupError> {
    struct AdapterApplier<'a>(&'a dyn StartupAdapter);
    impl RollbackApplier for AdapterApplier<'_> {
        fn current_state(&self, target_str: &str) -> Result<String, String> {
            let target = parse_target_id(target_str);
            let enabled = self.0.is_enabled(&target)?;
            Ok(if enabled { "enabled" } else { "disabled" }.to_string())
        }

        fn apply_restore(&self, artifact: &BackupArtifact) -> Result<(), String> {
            let target: StartupTarget =
                serde_json::from_str(&artifact.payload).map_err(|e| e.to_string())?;
            self.0.set_enabled(&target, true)
        }
    }

    let catalog = ActionCatalog::new();
    let rollback = RollbackManager::new(backup_mgr, &catalog);
    let applier = AdapterApplier(adapter);
    Ok(rollback.recover_action(db, action_id, &applier)?)
}

fn parse_target_id(id: &str) -> StartupTarget {
    if let Some(task_path) = id.strip_prefix("task:") {
        StartupTarget::ScheduledTask {
            task_path: task_path.to_string(),
        }
    } else if let Some(file_path) = id.strip_prefix("file:") {
        StartupTarget::StartupFolder {
            file_path: file_path.to_string(),
        }
    } else if let Some((hive_key, name)) = id.rsplit_once('\\') {
        StartupTarget::RegistryRun {
            hive_key: hive_key.to_string(),
            name: name.to_string(),
            command: String::new(),
        }
    } else {
        StartupTarget::ScheduledTask {
            task_path: id.to_string(),
        }
    }
}

/// Registry Run entries come with an HKCU/HKLM location; everything else from the scan
/// is a file inside a Startup folder.
pub fn startup_target_from_location(hive_key: &str, name: &str, command: &str) -> StartupTarget {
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

/// True when a location string points inside a Windows Startup folder.
pub fn is_startup_folder_location(hive_key: &str) -> bool {
    let normalized = hive_key.replace('/', "\\").to_ascii_lowercase();
    normalized.contains("\\start menu\\programs\\startup")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::RestorePointProvider;
    use std::sync::Mutex;

    struct OkRp;
    impl RestorePointProvider for OkRp {
        fn create_restore_point(&self, _: &str) -> Result<String, String> {
            Ok("RP-ST-1".to_string())
        }
    }

    struct MockStartup {
        enabled: Mutex<bool>,
    }

    impl StartupAdapter for MockStartup {
        fn is_enabled(&self, _target: &StartupTarget) -> Result<bool, String> {
            Ok(*self.enabled.lock().unwrap())
        }

        fn set_enabled(&self, _target: &StartupTarget, enabled: bool) -> Result<(), String> {
            *self.enabled.lock().unwrap() = enabled;
            Ok(())
        }
    }

    #[test]
    fn startup_disable_and_rollback_cycle() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let adapter = MockStartup {
            enabled: Mutex::new(true),
        };
        let sid = db.create_session("lightener", "running", "{}").unwrap();
        let target = StartupTarget::RegistryRun {
            hive_key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
            name: "OneDrive".to_string(),
            command: r"C:\OneDrive.exe".to_string(),
        };

        let aid = disable_startup_target(&db, &backup_mgr, &adapter, sid, &target).unwrap();
        assert!(!*adapter.enabled.lock().unwrap());

        let outcome = restore_startup_target(&db, &backup_mgr, &adapter, aid).unwrap();
        assert!(matches!(outcome, RollbackOutcome::RolledBack { .. }));
        assert!(*adapter.enabled.lock().unwrap());
    }

    #[test]
    fn startup_folder_file_disable_and_restore_cycle() {
        let dir = tempfile::tempdir().unwrap();
        let startup_dir = dir.path().join("Startup");
        std::fs::create_dir_all(&startup_dir).unwrap();
        let shortcut = startup_dir.join("DemoApp.lnk");
        std::fs::write(&shortcut, b"shortcut-bytes").unwrap();

        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().join("backups"), Box::new(OkRp));
        let adapter = WindowsStartupAdapter;
        let sid = db.create_session("lightener", "running", "{}").unwrap();
        let target = StartupTarget::StartupFolder {
            file_path: shortcut.to_string_lossy().to_string(),
        };

        assert!(adapter.is_enabled(&target).unwrap());
        let aid = disable_startup_target(&db, &backup_mgr, &adapter, sid, &target).unwrap();
        assert!(!shortcut.exists());
        assert!(startup_dir.join("DemoApp.lnk.enteng-disabled").exists());
        assert!(!adapter.is_enabled(&target).unwrap());

        let outcome = restore_startup_target(&db, &backup_mgr, &adapter, aid).unwrap();
        assert!(matches!(outcome, RollbackOutcome::RolledBack { .. }));
        assert!(shortcut.exists());
        assert!(adapter.is_enabled(&target).unwrap());
    }

    #[test]
    fn failed_startup_mutation_marks_action_failed() {
        struct FailingStartup;
        impl StartupAdapter for FailingStartup {
            fn is_enabled(&self, _target: &StartupTarget) -> Result<bool, String> {
                Ok(true)
            }
            fn set_enabled(&self, _target: &StartupTarget, _enabled: bool) -> Result<(), String> {
                Err("akses ditolak".to_string())
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let sid = db.create_session("lightener", "running", "{}").unwrap();
        let target = StartupTarget::RegistryRun {
            hive_key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
            name: "Demo".to_string(),
            command: r"C:\Demo.exe".to_string(),
        };

        assert!(disable_startup_target(&db, &backup_mgr, &FailingStartup, sid, &target).is_err());
        let actions = db.list_actions_for_session(sid).unwrap();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].status, "failed");
    }
}
