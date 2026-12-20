use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::actions::{ActionCatalog, RecoveryMode};
use crate::db::{Database, DbError};
use crate::recovery::backup::{BackupArtifact, BackupError, BackupManager};

#[derive(Debug, Error)]
pub enum RollbackError {
    #[error("tindakan {0} tidak ditemukan")]
    ActionNotFound(i64),
    #[error("spesifikasi tindakan {0} tidak ada di katalog")]
    UnknownAction(String),
    #[error("cadangan tidak tersedia atau tidak valid: {0}")]
    MissingOrInvalidBackup(String),
    #[error("kesalahan pemulihan: {0}")]
    RestoreFailed(String),
    #[error("kesalahan database: {0}")]
    Db(#[from] DbError),
    #[error("kesalahan cadangan: {0}")]
    Backup(#[from] BackupError),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowsRecoveryGuide {
    pub action_key: String,
    pub scope: String,
    pub backup_reference: Option<String>,
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RollbackOutcome {
    RolledBack {
        action_id: i64,
        restored_target: String,
    },
    ConflictDetected {
        action_id: i64,
        reason: String,
    },
    GuidedWindowsRecovery(WindowsRecoveryGuide),
}

pub trait RollbackApplier: Send + Sync {
    fn current_state(&self, target: &str) -> Result<String, String>;
    fn apply_restore(&self, artifact: &BackupArtifact) -> Result<(), String>;
}

pub struct RollbackManager<'a> {
    backups: &'a BackupManager,
    catalog: &'a ActionCatalog,
}

impl<'a> RollbackManager<'a> {
    pub fn new(backups: &'a BackupManager, catalog: &'a ActionCatalog) -> Self {
        Self { backups, catalog }
    }

    pub fn recover_action(
        &self,
        db: &Database,
        action_id: i64,
        applier: &dyn RollbackApplier,
    ) -> Result<RollbackOutcome, RollbackError> {
        let action = db
            .get_action(action_id)?
            .ok_or(RollbackError::ActionNotFound(action_id))?;
        let spec = self
            .catalog
            .get(&action.action_key)
            .ok_or_else(|| RollbackError::UnknownAction(action.action_key.clone()))?;

        let backup_records = db.list_backups_for_action(action_id)?;

        if spec.recovery_mode == RecoveryMode::WindowsRecoveryGuided {
            let rp_ref = backup_records
                .iter()
                .find(|b| b.kind == "restore_point")
                .map(|b| b.locator.clone());
            return Ok(RollbackOutcome::GuidedWindowsRecovery(
                WindowsRecoveryGuide {
                    action_key: spec.key.clone(),
                    scope: format!(
                        "Pemulihan terpandu Windows untuk '{}' ({})",
                        spec.title, spec.description
                    ),
                    backup_reference: rp_ref.clone(),
                    steps: vec![
                        "Buka Windows Recovery / System Restore (`rstrui.exe`).".to_string(),
                        format!(
                            "Pilih titik pemulihan terkait: {}",
                            rp_ref.unwrap_or_else(|| "Restore Point terbaru".to_string())
                        ),
                        "Ikuti wizard Windows untuk mengembalikan kondisi sistem sebelum tindakan."
                            .to_string(),
                    ],
                },
            ));
        }

        let artifact_rec = backup_records
            .iter()
            .find(|b| b.kind != "restore_point" && b.status == "verified")
            .ok_or_else(|| {
                RollbackError::MissingOrInvalidBackup(
                    "tidak ada cadangan langsung yang terverifikasi".to_string(),
                )
            })?;

        let artifact = self.backups.load_artifact(&artifact_rec.locator)?;

        if let Some(expected_post) = &artifact.expected_post_state {
            let current = applier
                .current_state(&artifact.target)
                .map_err(RollbackError::RestoreFailed)?;
            if &current != expected_post {
                let reason = format!(
                    "Target '{}' telah berubah di luar EntengRS (diharapkan '{}', saat ini '{}'). Rollback dihentikan agar perubahan baru tidak tertimpa.",
                    artifact.target, expected_post, current
                );
                db.append_event(action_id, "warn", &reason)?;
                return Ok(RollbackOutcome::ConflictDetected { action_id, reason });
            }
        }

        applier
            .apply_restore(&artifact)
            .map_err(RollbackError::RestoreFailed)?;
        db.update_backup_status(artifact_rec.id, "used")?;
        db.update_action_status(action_id, "rolled_back", None)?;
        db.append_event(
            action_id,
            "info",
            &format!("Rollback berhasil untuk target '{}'", artifact.target),
        )?;

        Ok(RollbackOutcome::RolledBack {
            action_id,
            restored_target: artifact.target,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::BackupKind;
    use crate::recovery::backup::{BackupSpec, RestorePointProvider};
    use std::sync::Mutex;

    struct OkRp;
    impl RestorePointProvider for OkRp {
        fn create_restore_point(&self, _: &str) -> Result<String, String> {
            Ok("RP-99".to_string())
        }
    }

    struct MockApplier {
        state: Mutex<String>,
    }

    impl RollbackApplier for MockApplier {
        fn current_state(&self, _target: &str) -> Result<String, String> {
            Ok(self.state.lock().unwrap().clone())
        }

        fn apply_restore(&self, artifact: &BackupArtifact) -> Result<(), String> {
            *self.state.lock().unwrap() = artifact.payload.clone();
            Ok(())
        }
    }

    #[test]
    fn direct_rollback_restores_when_state_matches_and_blocks_on_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let catalog = ActionCatalog::new();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let rollback_mgr = RollbackManager::new(&backup_mgr, &catalog);

        let sid = db.create_session("lightener", "succeeded", "{}").unwrap();
        let aid = db
            .insert_action(sid, "lightener.startup", "succeeded", "{}")
            .unwrap();
        backup_mgr
            .ensure_mandatory_backups(
                &db,
                aid,
                &[BackupKind::Registry],
                &BackupSpec {
                    action_key: "lightener.startup",
                    target: "HKCU\\Run\\App",
                    payload: "enabled",
                    expected_post_state: Some("disabled"),
                },
            )
            .unwrap();

        let applier_conflict = MockApplier {
            state: Mutex::new("modified_externally".to_string()),
        };
        let outcome = rollback_mgr
            .recover_action(&db, aid, &applier_conflict)
            .unwrap();
        assert!(matches!(outcome, RollbackOutcome::ConflictDetected { .. }));

        let applier_ok = MockApplier {
            state: Mutex::new("disabled".to_string()),
        };
        let outcome_ok = rollback_mgr.recover_action(&db, aid, &applier_ok).unwrap();
        assert!(matches!(outcome_ok, RollbackOutcome::RolledBack { .. }));
        assert_eq!(*applier_ok.state.lock().unwrap(), "enabled");
        assert_eq!(db.get_action(aid).unwrap().unwrap().status, "rolled_back");
    }

    #[test]
    fn guided_recovery_returns_validated_windows_steps() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let catalog = ActionCatalog::new();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let rollback_mgr = RollbackManager::new(&backup_mgr, &catalog);

        let sid = db.create_session("repair", "succeeded", "{}").unwrap();
        let aid = db
            .insert_action(sid, "repair.sfc", "succeeded", "{}")
            .unwrap();
        backup_mgr
            .ensure_mandatory_backups(
                &db,
                aid,
                &[BackupKind::RestorePoint],
                &BackupSpec {
                    action_key: "repair.sfc",
                    target: "Windows System Files",
                    payload: "{}",
                    expected_post_state: None,
                },
            )
            .unwrap();

        let applier = MockApplier {
            state: Mutex::new(String::new()),
        };
        let outcome = rollback_mgr.recover_action(&db, aid, &applier).unwrap();
        match outcome {
            RollbackOutcome::GuidedWindowsRecovery(guide) => {
                assert_eq!(guide.backup_reference.as_deref(), Some("RP-99"));
                assert!(!guide.steps.is_empty());
            }
            _ => panic!("expected guided recovery"),
        }
    }
}
