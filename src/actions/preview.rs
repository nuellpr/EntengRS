use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::actions::catalog::{
    validate_capability, ActionSpec, BackupKind, RecoveryMode, WindowsCapabilities,
};
use crate::i18n::{tr, tr_args};
use crate::ui::preferences::Language;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PreviewError {
    #[error("tindakan tidak didukung: {0}")]
    Unsupported(String),
    #[error("kondisi target berubah sejak pratinjau; buat pratinjau baru sebelum eksekusi")]
    TargetDrifted,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActionPreview {
    pub action_key: String,
    pub target_summary: String,
    pub initial_state: String,
    pub prerequisites: Vec<String>,
    pub expected_impact: String,
    pub requires_uac: bool,
    pub may_require_reboot: bool,
    pub recovery_mode: RecoveryMode,
    pub recovery_method_label: String,
    pub required_backups: Vec<BackupKind>,
    pub state_fingerprint: String,
}

pub struct PreviewEngine;

impl PreviewEngine {
    /// Builds a strictly read-only preview of an action and computes a SHA-256 fingerprint of the target state.
    pub fn build_preview(
        spec: &ActionSpec,
        caps: &WindowsCapabilities,
        target_summary: impl Into<String>,
        initial_state: impl Into<String>,
        expected_impact: impl Into<String>,
        lang: Language,
    ) -> Result<ActionPreview, PreviewError> {
        let cap = validate_capability(spec, caps, lang);
        if !cap.supported {
            return Err(PreviewError::Unsupported(
                cap.reason
                    .unwrap_or_else(|| tr(lang, "preview.unsupported_default")),
            ));
        }

        let target_summary = target_summary.into();
        let initial_state = initial_state.into();
        let expected_impact = expected_impact.into();

        let mut prerequisites = Vec::new();
        if spec.requires_uac {
            prerequisites.push(tr(lang, "preview.prereq_uac"));
        }
        for backup in &spec.required_backups {
            prerequisites.push(tr_args(
                lang,
                "preview.prereq_backup",
                &[("backup", &format!("{backup:?}"))],
            ));
        }

        let recovery_method_label = match spec.recovery_mode {
            RecoveryMode::DirectRollback => tr(lang, "preview.recovery_direct"),
            RecoveryMode::WindowsRecoveryGuided => tr(lang, "preview.recovery_guided"),
        };

        let fingerprint = compute_fingerprint(&spec.key, &target_summary, &initial_state);

        Ok(ActionPreview {
            action_key: spec.key.clone(),
            target_summary,
            initial_state,
            prerequisites,
            expected_impact,
            requires_uac: spec.requires_uac,
            may_require_reboot: spec.may_require_reboot,
            recovery_mode: spec.recovery_mode,
            recovery_method_label,
            required_backups: spec.required_backups.clone(),
            state_fingerprint: fingerprint,
        })
    }

    /// Re-verifies that the live target state still matches the previewed fingerprint before execution.
    pub fn reverify_before_execute(
        preview: &ActionPreview,
        current_target_state: &str,
    ) -> Result<(), PreviewError> {
        let current_fp = compute_fingerprint(
            &preview.action_key,
            &preview.target_summary,
            current_target_state,
        );
        if current_fp != preview.state_fingerprint {
            return Err(PreviewError::TargetDrifted);
        }
        Ok(())
    }
}

pub fn compute_fingerprint(action_key: &str, target_summary: &str, state: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(action_key.as_bytes());
    hasher.update(b"|");
    hasher.update(target_summary.as_bytes());
    hasher.update(b"|");
    hasher.update(state.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::catalog::{ActionCatalog, TargetArch};

    fn test_caps() -> WindowsCapabilities {
        WindowsCapabilities {
            os_build: 22631,
            is_64bit: true,
            arch: TargetArch::X64,
            available_tools: vec!["sfc.exe".to_string(), "reg.exe".to_string()],
        }
    }

    #[test]
    fn dry_run_preview_and_reverify_match_when_unchanged() {
        let catalog = ActionCatalog::new();
        let spec = catalog.get("lightener.startup").unwrap();
        let state_before = "OneDrive=enabled";

        let preview = PreviewEngine::build_preview(
            spec,
            &test_caps(),
            "HKCU\\Run\\OneDrive",
            state_before,
            "Menonaktifkan 1 item startup",
            Language::Id,
        )
        .expect("build preview");

        assert!(PreviewEngine::reverify_before_execute(&preview, state_before).is_ok());
    }

    #[test]
    fn english_preview_labels_are_localized() {
        let catalog = ActionCatalog::new();
        let spec = catalog.get("lightener.startup").unwrap();
        let preview = PreviewEngine::build_preview(
            spec,
            &test_caps(),
            "HKCU\\Run\\OneDrive",
            "enabled",
            "Disable 1 startup item",
            Language::En,
        )
        .expect("build preview");
        assert_eq!(
            preview.recovery_method_label,
            "Direct rollback (1-click Undo from History)"
        );
        assert!(preview
            .prerequisites
            .iter()
            .any(|p| p.starts_with("Mandatory backup:")));
    }

    #[test]
    fn reverify_blocks_execution_when_target_drifted() {
        let catalog = ActionCatalog::new();
        let spec = catalog.get("lightener.startup").unwrap();
        let preview = PreviewEngine::build_preview(
            spec,
            &test_caps(),
            "HKCU\\Run\\OneDrive",
            "OneDrive=enabled",
            "Menonaktifkan 1 item startup",
            Language::Id,
        )
        .expect("build preview");

        let err = PreviewEngine::reverify_before_execute(&preview, "OneDrive=already_disabled")
            .unwrap_err();
        assert_eq!(err, PreviewError::TargetDrifted);
    }
}
