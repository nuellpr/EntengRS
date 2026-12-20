use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::actions::BackupKind;
use crate::db::{Database, DbError};
use crate::recovery::{BackupError, BackupManager, BackupSpec};
use crate::windows::{CommandRunner, ElevationError};

pub const WU_SERVICES: &[&str] = &["wuauserv", "bits", "cryptsvc", "msiserver"];

#[derive(Debug, Error)]
pub enum WindowsUpdateError {
    #[error("kesalahan perintah layanan: {0}")]
    Command(#[from] ElevationError),
    #[error("kesalahan I/O folder Windows Update: {0}")]
    Io(#[from] std::io::Error),
    #[error("kesalahan cadangan: {0}")]
    Backup(#[from] BackupError),
    #[error("kesalahan database: {0}")]
    Db(#[from] DbError),
    #[error("kesalahan serialisasi: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("konflik rollback Windows Update: {0}")]
    Conflict(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowsUpdateBackup {
    pub renamed_dirs: Vec<(PathBuf, PathBuf)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowsUpdateRepairResult {
    pub action_id: i64,
    pub stopped_services: Vec<String>,
    pub restarted_services: Vec<String>,
    pub renamed_dirs: Vec<(PathBuf, PathBuf)>,
    pub reboot_required: bool,
    pub succeeded: bool,
}

pub fn repair_windows_update(
    db: &Database,
    backup_mgr: &BackupManager,
    runner: &dyn CommandRunner,
    session_id: i64,
    software_dist_dir: &Path,
    catroot2_dir: &Path,
) -> Result<WindowsUpdateRepairResult, WindowsUpdateError> {
    let action_id = db.record_action_start_tx(
        session_id,
        "repair.windows_update",
        "{}",
        "Memulai pemulihan Windows Update",
    )?;

    let outcome: Result<WindowsUpdateRepairResult, WindowsUpdateError> = (|| {
        let mut stopped_services = Vec::new();
        for svc in WU_SERVICES {
            let out = runner.run("sc.exe", &["stop".to_string(), (*svc).to_string()])?;
            if out.exit_code == 0 || out.exit_code == 1062 {
                // 1062 = service has not been started
                stopped_services.push((*svc).to_string());
                db.append_event(action_id, "info", &format!("Layanan {svc} dihentikan."))?;
            } else {
                db.append_event(
                    action_id,
                    "warn",
                    &format!("Gagal menghentikan layanan {svc} (kode {}).", out.exit_code),
                )?;
            }
        }

        // Record the recovery artifact BEFORE renaming anything. It is rewritten with the
        // actual renamed folders once the renames succeed.
        let planned_payload = serde_json::to_string(&WindowsUpdateBackup {
            renamed_dirs: Vec::new(),
        })?;
        backup_mgr.ensure_mandatory_backups(
            db,
            action_id,
            &[BackupKind::Config],
            &BackupSpec {
                action_key: "repair.windows_update",
                target: "SoftwareDistribution & Catroot2",
                payload: &planned_payload,
                expected_post_state: None,
            },
        )?;

        let mut renamed_dirs = Vec::new();
        let mut reboot_required = false;
        for dir in [software_dist_dir, catroot2_dir] {
            if dir.exists() {
                let bak = dir.with_file_name(format!(
                    "{}.bak_{}",
                    dir.file_name().unwrap_or_default().to_string_lossy(),
                    action_id
                ));
                match std::fs::rename(dir, &bak) {
                    Ok(()) => {
                        renamed_dirs.push((dir.to_path_buf(), bak));
                        db.append_event(
                            action_id,
                            "info",
                            &format!("Folder '{}' dicadangkan.", dir.display()),
                        )?;
                    }
                    Err(_) => {
                        reboot_required = true;
                        db.append_event(
                            action_id,
                            "warn",
                            &format!("Folder '{}' terkunci; perlu reboot.", dir.display()),
                        )?;
                    }
                }
            }
        }

        if !renamed_dirs.is_empty() {
            let backup_payload = serde_json::to_string(&WindowsUpdateBackup {
                renamed_dirs: renamed_dirs.clone(),
            })?;
            if let Some(rec) = db
                .list_backups_for_action(action_id)?
                .into_iter()
                .find(|b| b.kind == "config" && b.status == "verified")
            {
                let _ = backup_mgr.rewrite_artifact_payload(&rec.locator, &backup_payload);
            }
        }

        let mut restarted_services = Vec::new();
        for svc in WU_SERVICES.iter().rev() {
            let out = runner.run("sc.exe", &["start".to_string(), (*svc).to_string()])?;
            if out.exit_code == 0 || out.exit_code == 1056 {
                restarted_services.push((*svc).to_string());
            } else {
                reboot_required = true;
                db.append_event(
                    action_id,
                    "warn",
                    &format!(
                        "Layanan {svc} belum dapat dimulai ulang (kode {}).",
                        out.exit_code
                    ),
                )?;
            }
        }

        let succeeded = !restarted_services.is_empty();
        let status = if reboot_required {
            "waiting_reboot"
        } else if succeeded {
            "succeeded"
        } else {
            "failed"
        };

        let result = WindowsUpdateRepairResult {
            action_id,
            stopped_services,
            restarted_services,
            renamed_dirs,
            reboot_required,
            succeeded,
        };
        db.update_action_status(action_id, status, Some(&serde_json::to_string(&result)?))?;
        Ok(result)
    })();

    match outcome {
        Ok(res) => Ok(res),
        Err(err) => {
            let error_json = serde_json::json!({ "error": err.to_string() }).to_string();
            let _ = db.update_action_status(action_id, "failed", Some(&error_json));
            let _ = db.append_event(action_id, "error", &err.to_string());
            Err(err)
        }
    }
}

pub fn rollback_windows_update(
    db: &Database,
    backup_mgr: &BackupManager,
    action_id: i64,
) -> Result<usize, WindowsUpdateError> {
    let backups = db.list_backups_for_action(action_id)?;
    let cfg = backups
        .iter()
        .find(|b| b.kind == "config" && b.status == "verified")
        .ok_or_else(|| {
            WindowsUpdateError::Backup(BackupError::MandatoryBackupFailed(
                "cadangan Windows Update tidak ditemukan".to_string(),
            ))
        })?;
    let artifact = backup_mgr.load_artifact(&cfg.locator)?;
    let data: WindowsUpdateBackup = serde_json::from_str(&artifact.payload)?;

    // Refuse to overwrite folders that Windows already recreated after the repair.
    for (orig, bak) in &data.renamed_dirs {
        if orig.exists() && bak.exists() {
            let reason = format!(
                "Folder '{}' sudah dibuat ulang oleh Windows; rollback dihentikan agar data baru tidak tertimpa.",
                orig.display()
            );
            db.append_event(action_id, "warn", &reason)?;
            return Err(WindowsUpdateError::Conflict(reason));
        }
    }

    let mut restored = 0;
    for (orig, bak) in &data.renamed_dirs {
        if bak.exists() && !orig.exists() {
            std::fs::rename(bak, orig)?;
            restored += 1;
        }
    }
    db.update_backup_status(cfg.id, "used")?;
    db.update_action_status(action_id, "rolled_back", None)?;
    db.append_event(
        action_id,
        "info",
        &format!("{restored} folder Windows Update dikembalikan dari cadangan."),
    )?;
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::RestorePointProvider;
    use crate::windows::CommandOutput;

    struct OkRp;
    impl RestorePointProvider for OkRp {
        fn create_restore_point(&self, _: &str) -> Result<String, String> {
            Ok("RP-WU".to_string())
        }
    }

    struct OkRunner;
    impl CommandRunner for OkRunner {
        fn run(&self, _exe: &str, _args: &[String]) -> Result<CommandOutput, ElevationError> {
            Ok(CommandOutput {
                exit_code: 0,
                stdout: "OK".to_string(),
                stderr: String::new(),
            })
        }
    }

    #[test]
    fn windows_update_repair_renames_and_rolls_back_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let sd = dir.path().join("SoftwareDistribution");
        let cr = dir.path().join("Catroot2");
        std::fs::create_dir_all(&sd).unwrap();
        std::fs::create_dir_all(&cr).unwrap();

        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().join("backups"), Box::new(OkRp));
        let sid = db.create_session("repair", "running", "{}").unwrap();

        let res = repair_windows_update(&db, &backup_mgr, &OkRunner, sid, &sd, &cr).unwrap();
        assert!(res.succeeded);
        assert!(!res.reboot_required);
        assert_eq!(res.renamed_dirs.len(), 2);
        assert!(!sd.exists());
        assert!(!cr.exists());

        let restored = rollback_windows_update(&db, &backup_mgr, res.action_id).unwrap();
        assert_eq!(restored, 2);
        assert!(sd.exists());
        assert!(cr.exists());
    }

    #[test]
    fn rollback_reports_conflict_when_windows_recreated_folder() {
        let dir = tempfile::tempdir().unwrap();
        let sd = dir.path().join("SoftwareDistribution");
        let cr = dir.path().join("Catroot2");
        std::fs::create_dir_all(&sd).unwrap();
        std::fs::create_dir_all(&cr).unwrap();

        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().join("backups"), Box::new(OkRp));
        let sid = db.create_session("repair", "running", "{}").unwrap();

        let res = repair_windows_update(&db, &backup_mgr, &OkRunner, sid, &sd, &cr).unwrap();
        // Simulate Windows recreating SoftwareDistribution after the repair.
        std::fs::create_dir_all(&sd).unwrap();

        let err = rollback_windows_update(&db, &backup_mgr, res.action_id).unwrap_err();
        assert!(matches!(err, WindowsUpdateError::Conflict(_)));
        assert!(sd.exists());
        assert!(!cr.exists());
    }
}
