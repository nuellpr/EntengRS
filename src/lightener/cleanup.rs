use std::path::{Path, PathBuf};

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::actions::BackupKind;
use crate::db::{Database, DbError};
use crate::recovery::{BackupError, BackupManager, BackupSpec};

#[derive(Debug, Error)]
pub enum CleanupError {
    #[error("kesalahan I/O pembersihan: {0}")]
    Io(#[from] std::io::Error),
    #[error("kesalahan serialisasi: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("kesalahan cadangan: {0}")]
    Backup(#[from] BackupError),
    #[error("kesalahan database: {0}")]
    Db(#[from] DbError),
    #[error("konflik pemulihan karantina: {0}")]
    RestoreConflict(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CleanupCategory {
    TempFiles,
    WindowsUpdateCache,
    BrowserAndShaderCache,
    OldLogs,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QuarantinedItem {
    pub original_path: PathBuf,
    pub quarantined_path: PathBuf,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QuarantineManifest {
    pub action_id: i64,
    pub category: CleanupCategory,
    pub expires_at: String,
    pub total_bytes_reclaimed: u64,
    pub items: Vec<QuarantinedItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CleanupResult {
    pub action_id: i64,
    pub files_moved: usize,
    #[serde(default)]
    pub files_skipped: usize,
    pub bytes_reclaimed: u64,
}

struct PlannedQuarantineItem {
    item: QuarantinedItem,
    src: PathBuf,
    dst: PathBuf,
}

pub fn cleanup_via_quarantine(
    db: &Database,
    backup_mgr: &BackupManager,
    quarantine_root: &Path,
    session_id: i64,
    category: CleanupCategory,
    target_files: &[PathBuf],
    retention_days: i64,
) -> Result<CleanupResult, CleanupError> {
    let preview = serde_json::json!({
        "category": category,
        "file_count": target_files.len(),
    })
    .to_string();

    let action_id = db.record_action_start_tx(
        session_id,
        "lightener.cleanup",
        &preview,
        &format!("Memindahkan {} file ke karantina", target_files.len()),
    )?;

    let action_q_dir = quarantine_root.join(format!("action_{action_id}"));
    let expires_at = (Utc::now() + Duration::days(retention_days.max(1))).to_rfc3339();

    // Phase 1 (read-only): plan items, hashing files as a stream so large caches do not
    // get loaded into memory.
    let mut planned: Vec<PlannedQuarantineItem> = Vec::new();
    let mut files_skipped: usize = 0;
    for (idx, src) in target_files.iter().enumerate() {
        if !src.is_file() {
            files_skipped += 1;
            continue;
        }
        let Ok(meta) = std::fs::metadata(src) else {
            files_skipped += 1;
            continue;
        };
        let Ok(sha) = sha256_file(src) else {
            files_skipped += 1;
            continue;
        };
        let file_name = src
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("file_{idx}"));
        let dst = action_q_dir.join(format!("{idx}_{file_name}"));
        planned.push(PlannedQuarantineItem {
            item: QuarantinedItem {
                original_path: src.clone(),
                quarantined_path: dst.clone(),
                bytes: meta.len(),
                sha256: sha,
            },
            src: src.clone(),
            dst,
        });
    }

    // Phase 2: persist the recovery manifest BEFORE moving any file, so a crash or
    // failure never leaves quarantined files without a rollback record.
    let planned_manifest = QuarantineManifest {
        action_id,
        category,
        expires_at: expires_at.clone(),
        total_bytes_reclaimed: planned.iter().map(|p| p.item.bytes).sum(),
        items: planned.iter().map(|p| p.item.clone()).collect(),
    };
    let planned_json = serde_json::to_string(&planned_manifest)?;

    std::fs::create_dir_all(&action_q_dir)?;
    if let Err(err) = backup_mgr.ensure_mandatory_backups(
        db,
        action_id,
        &[BackupKind::Quarantine],
        &BackupSpec {
            action_key: "lightener.cleanup",
            target: &action_q_dir.to_string_lossy(),
            payload: &planned_json,
            expected_post_state: None,
        },
    ) {
        let error_json = serde_json::json!({ "error": err.to_string() }).to_string();
        let _ = db.update_action_status(action_id, "failed", Some(&error_json));
        let _ = db.append_event(action_id, "error", &err.to_string());
        let _ = std::fs::remove_dir_all(&action_q_dir);
        return Err(err.into());
    }

    // Phase 3: move files into quarantine.
    let mut moved_items: Vec<QuarantinedItem> = Vec::new();
    let mut total_bytes: u64 = 0;
    for plan in planned {
        if move_file_cross_device(&plan.src, &plan.dst).is_err() {
            files_skipped += 1;
            continue;
        }
        total_bytes += plan.item.bytes;
        moved_items.push(plan.item);
    }

    // Phase 4: tighten the manifest to the items that actually moved.
    let moved_count = moved_items.len();
    if moved_count != planned_manifest.items.len() {
        let final_manifest = QuarantineManifest {
            action_id,
            category,
            expires_at,
            total_bytes_reclaimed: total_bytes,
            items: moved_items,
        };
        if let (Ok(final_json), Ok(backups)) = (
            serde_json::to_string(&final_manifest),
            db.list_backups_for_action(action_id),
        ) {
            if let Some(rec) = backups
                .iter()
                .find(|b| b.kind == "quarantine" && b.status == "verified")
            {
                let _ = backup_mgr.rewrite_artifact_payload(&rec.locator, &final_json);
            }
        }
    }

    let result = CleanupResult {
        action_id,
        files_moved: moved_count,
        files_skipped,
        bytes_reclaimed: total_bytes,
    };
    db.update_action_status(
        action_id,
        "succeeded",
        Some(&serde_json::to_string(&result)?),
    )?;
    db.append_event(
        action_id,
        "info",
        &format!(
            "{} file dipindahkan ke karantina ({} byte), {} file dilewati karena sedang digunakan.",
            result.files_moved, result.bytes_reclaimed, result.files_skipped
        ),
    )?;

    Ok(result)
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

pub fn restore_quarantined_files(
    db: &Database,
    backup_mgr: &BackupManager,
    action_id: i64,
) -> Result<usize, CleanupError> {
    let backups = db.list_backups_for_action(action_id)?;
    let q_rec = backups
        .iter()
        .find(|b| b.kind == "quarantine" && b.status == "verified")
        .ok_or_else(|| {
            CleanupError::RestoreConflict(
                "cadangan karantina terverifikasi tidak ditemukan".to_string(),
            )
        })?;

    let artifact = backup_mgr.load_artifact(&q_rec.locator)?;
    let manifest: QuarantineManifest = serde_json::from_str(&artifact.payload)?;

    // Only items that were actually moved into quarantine can conflict with new files.
    // Items whose quarantine copy is gone and whose original still exists were never moved.
    for item in &manifest.items {
        if !item.quarantined_path.exists() {
            if item.original_path.exists() {
                continue;
            }
            return Err(CleanupError::RestoreConflict(format!(
                "File karantina untuk '{}' hilang; pemulihan dihentikan.",
                item.original_path.display()
            )));
        }
        if item.original_path.exists() {
            return Err(CleanupError::RestoreConflict(format!(
                "File baru sudah ada di '{}'; pemulihan dihentikan agar tidak menimpa.",
                item.original_path.display()
            )));
        }
    }

    let mut restored = 0;
    for item in &manifest.items {
        if !item.quarantined_path.exists() {
            continue;
        }
        if let Some(parent) = item.original_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        move_file_cross_device(&item.quarantined_path, &item.original_path)?;
        restored += 1;
    }

    db.update_backup_status(q_rec.id, "used")?;
    db.update_action_status(action_id, "rolled_back", None)?;
    db.append_event(
        action_id,
        "info",
        &format!("{restored} file berhasil dipulihkan dari karantina."),
    )?;

    Ok(restored)
}

#[cfg(windows)]
pub fn send_file_to_recycle_bin(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
        SHFILEOPSTRUCTW,
    };

    if !path.is_file() {
        return Err(format!("bukan file reguler: {}", path.display()));
    }

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    wide.push(0);

    let mut op = SHFILEOPSTRUCTW {
        hwnd: 0 as _,
        wFunc: FO_DELETE,
        pFrom: wide.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as _,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };

    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc == 0 && op.fAnyOperationsAborted == 0 {
        Ok(())
    } else {
        Err(format!(
            "gagal memindahkan '{}' ke Recycle Bin (kode {rc})",
            path.display()
        ))
    }
}

#[cfg(not(windows))]
pub fn send_file_to_recycle_bin(path: &Path) -> Result<(), String> {
    Err(format!(
        "Recycle Bin Windows tidak tersedia di platform ini: {}",
        path.display()
    ))
}

pub fn cleanup_to_recycle_bin(
    db: &Database,
    session_id: i64,
    category: CleanupCategory,
    target_files: &[PathBuf],
) -> Result<CleanupResult, CleanupError> {
    cleanup_to_recycle_bin_with(
        db,
        session_id,
        category,
        target_files,
        send_file_to_recycle_bin,
    )
}

pub fn cleanup_to_recycle_bin_with<F>(
    db: &Database,
    session_id: i64,
    category: CleanupCategory,
    target_files: &[PathBuf],
    mut move_fn: F,
) -> Result<CleanupResult, CleanupError>
where
    F: FnMut(&Path) -> Result<(), String>,
{
    let action_key = match category {
        CleanupCategory::TempFiles => "lightener.clean_temp",
        CleanupCategory::WindowsUpdateCache => "lightener.clean_wu_cache",
        CleanupCategory::BrowserAndShaderCache => "lightener.clean_browser_shader",
        CleanupCategory::OldLogs => "lightener.clean_old_logs",
    };

    let preview_json = serde_json::json!({
        "category": category,
        "target_count": target_files.len(),
        "recovery": "Windows Recycle Bin",
    })
    .to_string();

    let action_id = db.record_action_start_tx(
        session_id,
        action_key,
        &preview_json,
        "Memindahkan file sampah ke Windows Recycle Bin",
    )?;

    let mut files_moved = 0usize;
    let mut files_skipped = 0usize;
    let mut bytes_reclaimed = 0u64;

    for path in target_files {
        if !path.is_file() {
            files_skipped += 1;
            continue;
        }
        let size = match std::fs::metadata(path) {
            Ok(m) => m.len(),
            Err(_) => {
                files_skipped += 1;
                continue;
            }
        };
        if move_fn(path).is_err() {
            files_skipped += 1;
            continue;
        }
        files_moved += 1;
        bytes_reclaimed += size;
    }

    db.insert_backup(action_id, "recycle_bin", "Windows Recycle Bin", "verified")?;

    let result = CleanupResult {
        action_id,
        files_moved,
        files_skipped,
        bytes_reclaimed,
    };
    db.update_action_status(
        action_id,
        "succeeded",
        Some(&serde_json::to_string(&result)?),
    )?;
    db.append_event(
        action_id,
        "info",
        &format!(
            "{} file dipindahkan ke Recycle Bin ({} byte), {} file dilewati karena sedang digunakan.",
            result.files_moved, result.bytes_reclaimed, result.files_skipped
        ),
    )?;

    Ok(result)
}

fn move_file_cross_device(src: &Path, dst: &Path) -> std::io::Result<()> {
    match std::fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::copy(src, dst)?;
            if let Err(err) = std::fs::remove_file(src) {
                let _ = std::fs::remove_file(dst);
                return Err(err);
            }
            Ok(())
        }
    }
}

/// Roots that the cleaner is allowed to touch. Any path outside these roots supplied by
/// the frontend or CLI is ignored so arbitrary files cannot be recycled.
pub fn cleaner_allowed_roots() -> Vec<std::path::PathBuf> {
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

pub fn is_allowed_cleaner_path(path: &std::path::Path, roots: &[std::path::PathBuf]) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::RestorePointProvider;

    struct OkRp;
    impl RestorePointProvider for OkRp {
        fn create_restore_point(&self, _: &str) -> Result<String, String> {
            Ok("RP-CLN".to_string())
        }
    }

    #[test]
    fn quarantine_cleanup_and_restore_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let src_dir = dir.path().join("temp_src");
        let q_dir = dir.path().join("quarantine");
        let b_dir = dir.path().join("backups");
        std::fs::create_dir_all(&src_dir).unwrap();

        let f1 = src_dir.join("cache1.tmp");
        let f2 = src_dir.join("old.log");
        std::fs::write(&f1, b"hello-cache").unwrap();
        std::fs::write(&f2, b"old-log-data").unwrap();

        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(b_dir, Box::new(OkRp));
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let res = cleanup_via_quarantine(
            &db,
            &backup_mgr,
            &q_dir,
            sid,
            CleanupCategory::TempFiles,
            &[f1.clone(), f2.clone()],
            14,
        )
        .unwrap();

        assert_eq!(res.files_moved, 2);
        assert_eq!(res.bytes_reclaimed, 23);
        assert!(!f1.exists());
        assert!(!f2.exists());

        let restored = restore_quarantined_files(&db, &backup_mgr, res.action_id).unwrap();
        assert_eq!(restored, 2);
        assert!(f1.exists());
        assert!(f2.exists());
        assert_eq!(
            db.get_action(res.action_id).unwrap().unwrap().status,
            "rolled_back"
        );
    }

    #[test]
    fn restore_stops_on_destination_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let src_dir = dir.path().join("src");
        std::fs::create_dir_all(&src_dir).unwrap();
        let f1 = src_dir.join("a.tmp");
        std::fs::write(&f1, b"old").unwrap();

        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().join("backups"), Box::new(OkRp));
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let res = cleanup_via_quarantine(
            &db,
            &backup_mgr,
            &dir.path().join("quarantine"),
            sid,
            CleanupCategory::TempFiles,
            std::slice::from_ref(&f1),
            14,
        )
        .unwrap();

        std::fs::write(&f1, b"new-external-file").unwrap();
        let err = restore_quarantined_files(&db, &backup_mgr, res.action_id).unwrap_err();
        assert!(matches!(err, CleanupError::RestoreConflict(_)));
        assert_eq!(std::fs::read(&f1).unwrap(), b"new-external-file");
    }

    #[test]
    fn skips_locked_or_unreadable_files_gracefully() {
        let dir = tempfile::tempdir().unwrap();
        let src_dir = dir.path().join("src_locked");
        std::fs::create_dir_all(&src_dir).unwrap();
        let valid_file = src_dir.join("ok.tmp");
        let missing_or_dir = src_dir.join("dir_not_file");
        std::fs::write(&valid_file, b"cleanable").unwrap();
        std::fs::create_dir_all(&missing_or_dir).unwrap();

        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().join("backups"), Box::new(OkRp));
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let res = cleanup_via_quarantine(
            &db,
            &backup_mgr,
            &dir.path().join("quarantine"),
            sid,
            CleanupCategory::TempFiles,
            &[valid_file.clone(), missing_or_dir],
            14,
        )
        .unwrap();

        assert_eq!(res.files_moved, 1);
        assert_eq!(res.bytes_reclaimed, 9);
        assert!(!valid_file.exists());
    }

    #[test]
    fn backup_failure_leaves_files_untouched_and_marks_action_failed() {
        let dir = tempfile::tempdir().unwrap();
        let src_dir = dir.path().join("src");
        std::fs::create_dir_all(&src_dir).unwrap();
        let f1 = src_dir.join("keep.tmp");
        std::fs::write(&f1, b"precious-data").unwrap();

        // Make backups_dir a regular file so creating the backup artifact fails.
        let bad_backups = dir.path().join("backups_is_a_file");
        std::fs::write(&bad_backups, b"not a directory").unwrap();

        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(bad_backups, Box::new(OkRp));
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let err = cleanup_via_quarantine(
            &db,
            &backup_mgr,
            &dir.path().join("quarantine"),
            sid,
            CleanupCategory::TempFiles,
            std::slice::from_ref(&f1),
            14,
        )
        .unwrap_err();

        assert!(matches!(err, CleanupError::Backup(_)));
        assert!(
            f1.exists(),
            "file tidak boleh dipindah bila cadangan wajib gagal"
        );
        let actions = db.list_actions_for_session(sid).unwrap();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].status, "failed");
    }

    #[test]
    fn cleanup_to_recycle_bin_with_skips_locked_and_records_audit() {
        let dir = tempfile::tempdir().unwrap();
        let ok_file = dir.path().join("junk.tmp");
        let locked_file = dir.path().join("locked.tmp");
        std::fs::write(&ok_file, b"123456").unwrap();
        std::fs::write(&locked_file, b"locked-data").unwrap();

        let db = Database::open_in_memory().unwrap();
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let res = cleanup_to_recycle_bin_with(
            &db,
            sid,
            CleanupCategory::TempFiles,
            &[ok_file.clone(), locked_file.clone()],
            |p| {
                if p == locked_file {
                    Err("file sedang digunakan".to_string())
                } else {
                    std::fs::remove_file(p).map_err(|e| e.to_string())
                }
            },
        )
        .unwrap();

        assert_eq!(res.files_moved, 1);
        assert_eq!(res.files_skipped, 1);
        assert_eq!(res.bytes_reclaimed, 6);
        assert!(!ok_file.exists());
        assert!(locked_file.exists());

        let backups = db.list_backups_for_action(res.action_id).unwrap();
        assert_eq!(backups.len(), 1);
        assert_eq!(backups[0].kind, "recycle_bin");
        assert_eq!(backups[0].status, "verified");
    }
}
