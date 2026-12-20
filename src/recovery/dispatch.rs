use crate::actions::{ActionCatalog, RecoveryMode};
use crate::db::Database;
use crate::i18n::{tr, tr_args};
use crate::lightener::{
    restore_appx_package, restore_quarantined_files, restore_startup_target,
    rollback_setting_change, WindowsAppxAdapter, WindowsSettingsAdapter, WindowsStartupAdapter,
};
use crate::recovery::backup::{BackupArtifact, BackupManager};
use crate::recovery::rollback::{RollbackApplier, RollbackManager, RollbackOutcome};
use crate::repair::rollback_windows_update;
use crate::ui::preferences::Language;

/// Dispatches a rollback for a recorded action: applies the real restore for direct-rollback
/// actions, detects conflicts, and returns guided recovery steps for Windows-guided actions.
/// Shared by the Tauri command layer and the CLI so both obey the same recovery contract.
pub fn rollback_action(
    db: &Database,
    backup_mgr: &BackupManager,
    action_id: i64,
    lang: Language,
) -> Result<String, String> {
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
                restore_quarantined_files(db, backup_mgr, action_id).map_err(|e| e.to_string())?;
            Ok(tr_args(
                lang,
                "msg.files_restored",
                &[("count", &count.to_string())],
            ))
        }
        "lightener.startup" => {
            let outcome = restore_startup_target(db, backup_mgr, &WindowsStartupAdapter, action_id)
                .map_err(|e| e.to_string())?;
            Ok(format_rollback_outcome(outcome, lang))
        }
        "lightener.settings" | "lightener.tweaks" => {
            let outcome =
                rollback_setting_change(db, backup_mgr, &WindowsSettingsAdapter, action_id)
                    .map_err(|e| e.to_string())?;
            Ok(format_rollback_outcome(outcome, lang))
        }
        "lightener.appx" => {
            restore_appx_package(db, backup_mgr, &WindowsAppxAdapter, action_id)
                .map_err(|e| e.to_string())?;
            Ok(tr(lang, "msg.uwp_reinstalled"))
        }
        "repair.windows_update" => {
            let count =
                rollback_windows_update(db, backup_mgr, action_id).map_err(|e| e.to_string())?;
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
            impl RollbackApplier for GuidedOnly {
                fn current_state(&self, _: &str) -> Result<String, String> {
                    Ok(String::new())
                }
                fn apply_restore(&self, _: &BackupArtifact) -> Result<(), String> {
                    Ok(())
                }
            }
            let rm = RollbackManager::new(backup_mgr, &catalog);
            let outcome = rm
                .recover_action(db, action_id, &GuidedOnly)
                .map_err(|e| e.to_string())?;
            Ok(format_rollback_outcome(outcome, lang))
        }
    }
}

pub fn format_rollback_outcome(outcome: RollbackOutcome, lang: Language) -> String {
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
