use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::db::{Database, DbError};
use crate::lightener::{
    cleanup_via_quarantine, restore_quarantined_files, CleanupCategory, CleanupError,
};
use crate::recovery::BackupManager;
use crate::windows::{CommandRunner, ElevationError, ParameterValidator, ValidatedActionRequest};

#[derive(Debug, Error)]
pub enum ShellRepairError {
    #[error("kesalahan perintah shell: {0}")]
    Command(#[from] ElevationError),
    #[error("kesalahan karantina cache shell: {0}")]
    Cleanup(#[from] CleanupError),
    #[error("kesalahan database: {0}")]
    Db(#[from] DbError),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShellRepairResult {
    pub action_id: i64,
    pub cache_files_quarantined: usize,
    pub explorer_restarted: bool,
    pub store_repaired: bool,
}

pub fn repair_shell_and_cache(
    db: &Database,
    backup_mgr: &BackupManager,
    runner: &dyn CommandRunner,
    quarantine_root: &Path,
    session_id: i64,
    cache_files: &[PathBuf],
    repair_store: bool,
) -> Result<ShellRepairResult, ShellRepairError> {
    let kill_req = ValidatedActionRequest {
        action_key: "repair.shell".to_string(),
        executable: "taskkill.exe".to_string(),
        args: vec![
            "/F".to_string(),
            "/IM".to_string(),
            "explorer.exe".to_string(),
        ],
    };
    ParameterValidator::validate(&kill_req)?;
    let _ = runner.run(&kill_req.executable, &kill_req.args)?;

    let cleanup_res = cleanup_via_quarantine(
        db,
        backup_mgr,
        quarantine_root,
        session_id,
        CleanupCategory::BrowserAndShaderCache,
        cache_files,
        14,
    )?;

    let start_req = ValidatedActionRequest {
        action_key: "repair.shell".to_string(),
        executable: "explorer.exe".to_string(),
        args: vec![],
    };
    ParameterValidator::validate(&start_req)?;
    // explorer.exe is the long-lived shell process: spawning it detached avoids blocking
    // until the user closes Explorer.
    let explorer_restarted = runner
        .spawn_detached(&start_req.executable, &start_req.args)
        .is_ok();

    let mut store_repaired = false;
    if repair_store {
        let store_req = ValidatedActionRequest {
            action_key: "repair.shell".to_string(),
            executable: "powershell.exe".to_string(),
            args: vec![
                "-NoProfile".to_string(),
                "-NonInteractive".to_string(),
                "-Command".to_string(),
                "Add-AppxPackage -RegisterByFamilyName -MainPackage Microsoft.WindowsStore_8wekyb3d8bbwe".to_string(),
            ],
        };
        ParameterValidator::validate(&store_req)?;
        let out = runner.run(&store_req.executable, &store_req.args)?;
        store_repaired = out.exit_code == 0;
    }

    db.append_event(
        cleanup_res.action_id,
        "info",
        &format!(
            "Perbaikan shell selesai: {} cache dikarantina, explorer_restarted={}, store_repaired={}",
            cleanup_res.files_moved, explorer_restarted, store_repaired
        ),
    )?;

    Ok(ShellRepairResult {
        action_id: cleanup_res.action_id,
        cache_files_quarantined: cleanup_res.files_moved,
        explorer_restarted,
        store_repaired,
    })
}

pub fn rollback_shell_cache(
    db: &Database,
    backup_mgr: &BackupManager,
    action_id: i64,
) -> Result<usize, ShellRepairError> {
    Ok(restore_quarantined_files(db, backup_mgr, action_id)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::RestorePointProvider;
    use crate::windows::CommandOutput;
    use std::sync::Mutex;

    struct OkRp;
    impl RestorePointProvider for OkRp {
        fn create_restore_point(&self, _: &str) -> Result<String, String> {
            Ok("RP-SHL".to_string())
        }
    }

    struct MockRunner {
        commands: Mutex<Vec<String>>,
    }

    impl CommandRunner for MockRunner {
        fn run(&self, exe: &str, _args: &[String]) -> Result<CommandOutput, ElevationError> {
            self.commands.lock().unwrap().push(exe.to_string());
            Ok(CommandOutput {
                exit_code: 0,
                stdout: "OK".to_string(),
                stderr: String::new(),
            })
        }

        fn spawn_detached(&self, exe: &str, _args: &[String]) -> Result<(), ElevationError> {
            self.commands.lock().unwrap().push(exe.to_string());
            Ok(())
        }
    }

    #[test]
    fn shell_repair_quarantines_cache_restarts_explorer_and_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = dir.path().join("explorer_cache");
        std::fs::create_dir_all(&cache_dir).unwrap();
        let icon_db = cache_dir.join("iconcache_32.db");
        std::fs::write(&icon_db, b"icon-cache-bytes").unwrap();

        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().join("backups"), Box::new(OkRp));
        let runner = MockRunner {
            commands: Mutex::new(Vec::new()),
        };
        let sid = db.create_session("repair", "running", "{}").unwrap();

        let res = repair_shell_and_cache(
            &db,
            &backup_mgr,
            &runner,
            &dir.path().join("quarantine"),
            sid,
            std::slice::from_ref(&icon_db),
            true,
        )
        .unwrap();

        assert_eq!(res.cache_files_quarantined, 1);
        assert!(res.explorer_restarted);
        assert!(res.store_repaired);
        assert!(!icon_db.exists());

        let restored = rollback_shell_cache(&db, &backup_mgr, res.action_id).unwrap();
        assert_eq!(restored, 1);
        assert!(icon_db.exists());
    }
}
