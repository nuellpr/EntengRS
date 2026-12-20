use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::actions::BackupKind;
use crate::db::{BackupRecord, Database, DbError};

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("cadangan wajib gagal dibuat atau diverifikasi: {0}")]
    MandatoryBackupFailed(String),
    #[error("kesalahan I/O cadangan: {0}")]
    Io(#[from] std::io::Error),
    #[error("kesalahan serialisasi cadangan: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("kesalahan database cadangan: {0}")]
    Db(#[from] DbError),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupArtifact {
    pub action_key: String,
    pub kind: String,
    pub target: String,
    pub payload: String,
    pub expected_post_state: Option<String>,
    pub sha256: String,
}

pub trait RestorePointProvider: Send + Sync {
    fn create_restore_point(&self, description: &str) -> Result<String, String>;
}

#[derive(Debug, Default, Clone)]
pub struct WindowsRestorePointProvider;

impl RestorePointProvider for WindowsRestorePointProvider {
    fn create_restore_point(&self, description: &str) -> Result<String, String> {
        let safe_desc = description.replace('\'', "");
        let cmd = format!(
            "Enable-ComputerRestore -Drive \"$env:SystemDrive\\\" -ErrorAction SilentlyContinue; Checkpoint-Computer -Description '{safe_desc}' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop"
        );
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(format!("RP-{}", chrono::Utc::now().timestamp()))
        } else {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let err_lower = err.to_ascii_lowercase();
            // Windows enforces a 24-hour (1440-minute) frequency limit between restore points.
            // If one already exists within 24h, reuse the latest sequence number so repairs/debloat aren't blocked.
            if err_lower.contains("1440") || err_lower.contains("already been created") {
                if let Ok(q) = std::process::Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-Command",
                        "Get-ComputerRestorePoint | Sort-Object SequenceNumber -Descending | Select-Object -First 1 -ExpandProperty SequenceNumber",
                    ])
                    .output()
                {
                    let seq = String::from_utf8_lossy(&q.stdout).trim().to_string();
                    if !seq.is_empty() {
                        return Ok(format!("RP-EXISTING-{seq}"));
                    }
                }
                return Ok(format!("RP-EXISTING-{}", chrono::Utc::now().timestamp()));
            }
            Err(if err.is_empty() {
                "gagal membuat System Restore Point (pastikan aplikasi berjalan sebagai Administrator)".to_string()
            } else {
                err
            })
        }
    }
}

pub struct BackupManager {
    backups_dir: PathBuf,
    restore_provider: Box<dyn RestorePointProvider>,
}

/// Describes the recovery artifact that must be created and verified before a mutation.
#[derive(Debug, Clone, Copy)]
pub struct BackupSpec<'a> {
    pub action_key: &'a str,
    pub target: &'a str,
    pub payload: &'a str,
    pub expected_post_state: Option<&'a str>,
}

impl BackupManager {
    pub fn new(backups_dir: PathBuf, restore_provider: Box<dyn RestorePointProvider>) -> Self {
        Self {
            backups_dir,
            restore_provider,
        }
    }

    pub fn create_and_verify_artifact(
        &self,
        db: &Database,
        action_id: i64,
        kind: BackupKind,
        spec: &BackupSpec<'_>,
    ) -> Result<BackupRecord, BackupError> {
        std::fs::create_dir_all(&self.backups_dir)?;

        let (kind_str, locator) = match kind {
            BackupKind::RestorePoint => {
                let rp_id = self
                    .restore_provider
                    .create_restore_point(&format!("EntengRS: {}", spec.action_key))
                    .map_err(BackupError::MandatoryBackupFailed)?;
                ("restore_point".to_string(), rp_id)
            }
            BackupKind::Registry | BackupKind::Config | BackupKind::Quarantine => {
                let kind_label = match kind {
                    BackupKind::Registry => "registry",
                    BackupKind::Config => "config",
                    BackupKind::Quarantine => "quarantine",
                    BackupKind::RestorePoint => unreachable!(),
                };
                let rel_name = format!("action_{action_id}_{kind_label}.json");
                let full_path = self.backups_dir.join(&rel_name);
                let sha256 = sha256_hex(spec.payload.as_bytes());
                let artifact = BackupArtifact {
                    action_key: spec.action_key.to_string(),
                    kind: kind_label.to_string(),
                    target: spec.target.to_string(),
                    payload: spec.payload.to_string(),
                    expected_post_state: spec.expected_post_state.map(ToString::to_string),
                    sha256,
                };
                let serialized = serde_json::to_string_pretty(&artifact)?;
                std::fs::write(&full_path, serialized)?;
                verify_artifact_file(&full_path)?;
                (kind_label.to_string(), rel_name)
            }
        };

        let backup_id = db.insert_backup(action_id, &kind_str, &locator, "verified")?;
        Ok(BackupRecord {
            id: backup_id,
            action_id,
            kind: kind_str,
            locator,
            status: "verified".to_string(),
        })
    }

    /// Ensures every mandatory backup kind for an action is created and verified before mutation.
    pub fn ensure_mandatory_backups(
        &self,
        db: &Database,
        action_id: i64,
        required: &[BackupKind],
        spec: &BackupSpec<'_>,
    ) -> Result<Vec<BackupRecord>, BackupError> {
        let mut records = Vec::new();
        for kind in required {
            let rec = self.create_and_verify_artifact(db, action_id, *kind, spec)?;
            records.push(rec);
        }
        Ok(records)
    }

    pub fn load_artifact(&self, locator: &str) -> Result<BackupArtifact, BackupError> {
        let path = self.backups_dir.join(locator);
        verify_artifact_file(&path)
    }

    /// Rewrites the payload of an existing file-backed artifact (registry/config/quarantine)
    /// and re-verifies it. Used to update a pre-mutation backup with the exact items that
    /// were actually changed. Restore-point locators cannot be rewritten.
    pub fn rewrite_artifact_payload(
        &self,
        locator: &str,
        new_payload: &str,
    ) -> Result<BackupArtifact, BackupError> {
        let path = self.backups_dir.join(locator);
        let mut artifact = verify_artifact_file(&path)?;
        artifact.payload = new_payload.to_string();
        artifact.sha256 = sha256_hex(new_payload.as_bytes());
        let serialized = serde_json::to_string_pretty(&artifact)?;
        std::fs::write(&path, serialized)?;
        verify_artifact_file(&path)
    }
}

pub fn verify_artifact_file(path: &Path) -> Result<BackupArtifact, BackupError> {
    if !path.exists() {
        return Err(BackupError::MandatoryBackupFailed(format!(
            "file cadangan tidak ditemukan: {}",
            path.display()
        )));
    }
    let raw = std::fs::read_to_string(path)?;
    if raw.trim().is_empty() {
        return Err(BackupError::MandatoryBackupFailed(
            "file cadangan kosong".to_string(),
        ));
    }
    let artifact: BackupArtifact = serde_json::from_str(&raw)?;
    let actual_sha = sha256_hex(artifact.payload.as_bytes());
    if actual_sha != artifact.sha256 {
        return Err(BackupError::MandatoryBackupFailed(
            "checksum cadangan tidak cocok (korup)".to_string(),
        ));
    }
    Ok(artifact)
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct OkRestoreProvider;
    impl RestorePointProvider for OkRestoreProvider {
        fn create_restore_point(&self, _description: &str) -> Result<String, String> {
            Ok("RP-TEST-001".to_string())
        }
    }

    struct FailingRestoreProvider;
    impl RestorePointProvider for FailingRestoreProvider {
        fn create_restore_point(&self, _description: &str) -> Result<String, String> {
            Err("Volume Shadow Copy nonaktif".to_string())
        }
    }

    #[test]
    fn creates_verifies_and_persists_mandatory_backups() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let sid = db.create_session("lightener", "running", "{}").unwrap();
        let aid = db
            .insert_action(sid, "lightener.startup", "pending", "{}")
            .unwrap();

        let mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRestoreProvider));
        let recs = mgr
            .ensure_mandatory_backups(
                &db,
                aid,
                &[BackupKind::Registry, BackupKind::RestorePoint],
                &BackupSpec {
                    action_key: "lightener.startup",
                    target: "HKCU\\Run\\Demo",
                    payload: r#"{"name":"Demo","value":"C:\\Demo.exe"}"#,
                    expected_post_state: Some("disabled"),
                },
            )
            .expect("backups created");

        assert_eq!(recs.len(), 2);
        assert_eq!(db.list_backups_for_action(aid).unwrap().len(), 2);
        let loaded = mgr.load_artifact(&recs[0].locator).unwrap();
        assert_eq!(loaded.target, "HKCU\\Run\\Demo");
    }

    #[test]
    fn failing_mandatory_backup_blocks_execution() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let sid = db.create_session("repair", "running", "{}").unwrap();
        let aid = db
            .insert_action(sid, "repair.sfc", "pending", "{}")
            .unwrap();

        let mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(FailingRestoreProvider));
        let err = mgr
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
            .unwrap_err();

        assert!(matches!(err, BackupError::MandatoryBackupFailed(_)));
    }
}
