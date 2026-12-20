use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::actions::{ActionCatalog, BackupKind};
use crate::db::{Database, DbError};
use crate::recovery::{
    BackupArtifact, BackupError, BackupManager, BackupSpec, RollbackApplier, RollbackError,
    RollbackManager, RollbackOutcome,
};
use crate::windows::{
    is_elevated, ElevatedLauncher, ValidatedActionRequest, WindowsElevatedLauncher,
};

const BLOCKED_SECURITY_TARGETS: &[&str] = &[
    "windefend",
    "mpssvc",
    "securityhealthservice",
    "sense",
    "wscsvc",
    "smartscreen",
    "bdesvc",
    "bitlocker",
    "uac",
    "enablelua",
];

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("komponen keamanan inti '{0}' dilindungi dan tidak boleh dinonaktifkan")]
    SecurityComponentProtected(String),
    #[error("kesalahan pengaturan: {0}")]
    Adapter(String),
    #[error("kesalahan cadangan: {0}")]
    Backup(#[from] BackupError),
    #[error("kesalahan rollback: {0}")]
    Rollback(#[from] RollbackError),
    #[error("kesalahan database: {0}")]
    Db(#[from] DbError),
    #[error("kesalahan serialisasi: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SettingKind {
    BackgroundService,
    VisualEffect,
    PrivacyTelemetry,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SettingChange {
    pub kind: SettingKind,
    pub target_name: String,
    pub reg_key: String,
    pub reg_value: String,
    pub new_data: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SettingBackupPayload {
    change: SettingChange,
    previous_data: String,
}

pub trait SettingsAdapter: Send + Sync {
    fn read_setting(&self, reg_key: &str, reg_value: &str) -> Result<String, String>;
    fn write_setting(&self, reg_key: &str, reg_value: &str, data: &str) -> Result<(), String>;
}

#[derive(Debug, Default, Clone)]
pub struct WindowsSettingsAdapter;

impl SettingsAdapter for WindowsSettingsAdapter {
    fn read_setting(&self, reg_key: &str, reg_value: &str) -> Result<String, String> {
        let out = std::process::Command::new("reg.exe")
            .args(["query", reg_key, "/v", reg_value])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            Ok(parse_reg_query_value(&stdout).unwrap_or_default())
        } else {
            Ok(String::new())
        }
    }

    fn write_setting(&self, reg_key: &str, reg_value: &str, data: &str) -> Result<(), String> {
        let needs_admin = reg_key.trim().to_ascii_uppercase().starts_with("HKLM\\");

        if data.is_empty() {
            let args = vec![
                "delete".to_string(),
                reg_key.to_string(),
                "/v".to_string(),
                reg_value.to_string(),
                "/f".to_string(),
            ];
            if needs_admin && !is_elevated() {
                let req = ValidatedActionRequest {
                    action_key: "lightener.settings".to_string(),
                    executable: "reg.exe".to_string(),
                    args,
                };
                let out = WindowsElevatedLauncher
                    .launch_elevated(&req)
                    .map_err(|e| format!("{e}. Klik 'UAC: Standard User' di kiri bawah untuk jalankan sebagai Administrator."))?;
                if out.exit_code != 0 {
                    return Err(format!(
                        "reg.exe delete gagal dijalankan sebagai Administrator (kode {}).",
                        out.exit_code
                    ));
                }
                return Ok(());
            }
            let out = std::process::Command::new("reg.exe")
                .args(&args)
                .output()
                .map_err(|e| e.to_string())?;
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if out.status.success()
                || stderr.to_ascii_lowercase().contains("unable to find")
                || stderr
                    .to_ascii_lowercase()
                    .contains("tidak dapat menemukan")
            {
                return Ok(());
            }
            return Err(stderr);
        }

        let reg_type = reg_type_for_setting(reg_value, data);
        let args = vec![
            "add".to_string(),
            reg_key.to_string(),
            "/v".to_string(),
            reg_value.to_string(),
            "/t".to_string(),
            reg_type.to_string(),
            "/d".to_string(),
            data.to_string(),
            "/f".to_string(),
        ];

        if needs_admin && !is_elevated() {
            let req = ValidatedActionRequest {
                action_key: "lightener.settings".to_string(),
                executable: "reg.exe".to_string(),
                args,
            };
            let out = WindowsElevatedLauncher
                .launch_elevated(&req)
                .map_err(|e| format!("{e}. Klik 'UAC: Standard User' di kiri bawah untuk jalankan sebagai Administrator."))?;
            if out.exit_code != 0 {
                return Err(format!(
                    "reg.exe add gagal dijalankan sebagai Administrator (kode {}).",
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
            let key_upper = reg_key.to_ascii_uppercase();
            if !needs_admin
                && (key_upper.contains("DESKTOP")
                    || key_upper.contains("PERSONALIZE")
                    || key_upper.contains("EXPLORER"))
            {
                let _ = std::process::Command::new("rundll32.exe")
                    .args(["user32.dll,UpdatePerUserSystemParameters", "1,", "True"])
                    .spawn();
            }
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
}

pub fn reg_type_for_setting(reg_value: &str, data: &str) -> &'static str {
    if reg_value.eq_ignore_ascii_case("MenuShowDelay")
        || reg_value.eq_ignore_ascii_case("AutoEndTasks")
        || reg_value.eq_ignore_ascii_case("MouseSpeed")
        || reg_value.eq_ignore_ascii_case("Flags")
        || reg_value.eq_ignore_ascii_case("WaitToKillServiceTimeout")
        || data.parse::<u32>().is_err()
    {
        "REG_SZ"
    } else {
        "REG_DWORD"
    }
}

pub fn parse_reg_query_value(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        for kind in ["REG_DWORD", "REG_SZ", "REG_EXPAND_SZ"] {
            if let Some(idx) = trimmed.find(kind) {
                let raw = trimmed[idx + kind.len()..].trim();
                if kind == "REG_DWORD" {
                    if let Some(hex) = raw.strip_prefix("0x") {
                        if let Ok(num) = u32::from_str_radix(hex, 16) {
                            return Some(num.to_string());
                        }
                    }
                }
                return Some(raw.to_string());
            }
        }
    }
    None
}

pub fn ensure_not_core_security(change: &SettingChange) -> Result<(), SettingsError> {
    let haystack = format!(
        "{} {} {}",
        change.target_name, change.reg_key, change.reg_value
    )
    .to_ascii_lowercase();
    for protected in BLOCKED_SECURITY_TARGETS {
        if haystack.contains(protected) {
            return Err(SettingsError::SecurityComponentProtected(
                change.target_name.clone(),
            ));
        }
    }
    Ok(())
}

pub fn apply_setting_change(
    db: &Database,
    backup_mgr: &BackupManager,
    adapter: &dyn SettingsAdapter,
    session_id: i64,
    change: &SettingChange,
) -> Result<i64, SettingsError> {
    ensure_not_core_security(change)?;

    let previous_data = adapter
        .read_setting(&change.reg_key, &change.reg_value)
        .map_err(SettingsError::Adapter)?;

    let payload = serde_json::to_string(&SettingBackupPayload {
        change: change.clone(),
        previous_data,
    })?;

    let target_id = format!("{}\\{}", change.reg_key, change.reg_value);
    let action_id = db.record_action_start_tx(
        session_id,
        "lightener.settings",
        &payload,
        &format!(
            "Menyesuaikan pengaturan '{}' ({:?})",
            change.target_name, change.kind
        ),
    )?;

    let outcome: Result<(), SettingsError> = (|| {
        backup_mgr.ensure_mandatory_backups(
            db,
            action_id,
            &[BackupKind::Registry],
            &BackupSpec {
                action_key: "lightener.settings",
                target: &target_id,
                payload: &payload,
                expected_post_state: Some(&change.new_data),
            },
        )?;
        adapter
            .write_setting(&change.reg_key, &change.reg_value, &change.new_data)
            .map_err(SettingsError::Adapter)?;
        Ok(())
    })();

    match outcome {
        Ok(()) => {
            db.update_action_status(action_id, "succeeded", Some(r#"{"applied":true}"#))?;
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

pub fn rollback_setting_change(
    db: &Database,
    backup_mgr: &BackupManager,
    adapter: &dyn SettingsAdapter,
    action_id: i64,
) -> Result<RollbackOutcome, SettingsError> {
    struct AdapterApplier<'a>(&'a dyn SettingsAdapter);
    impl RollbackApplier for AdapterApplier<'_> {
        fn current_state(&self, target: &str) -> Result<String, String> {
            let (key, val) = target
                .rsplit_once('\\')
                .ok_or_else(|| "target registry tidak valid".to_string())?;
            self.0.read_setting(key, val)
        }

        fn apply_restore(&self, artifact: &BackupArtifact) -> Result<(), String> {
            let payload: SettingBackupPayload =
                serde_json::from_str(&artifact.payload).map_err(|e| e.to_string())?;
            self.0.write_setting(
                &payload.change.reg_key,
                &payload.change.reg_value,
                &payload.previous_data,
            )
        }
    }

    let catalog = ActionCatalog::new();
    let mgr = RollbackManager::new(backup_mgr, &catalog);
    Ok(mgr.recover_action(db, action_id, &AdapterApplier(adapter))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::RestorePointProvider;
    use std::sync::Mutex;

    struct OkRp;
    impl RestorePointProvider for OkRp {
        fn create_restore_point(&self, _: &str) -> Result<String, String> {
            Ok("RP-SET".to_string())
        }
    }

    struct MockSettings {
        val: Mutex<String>,
    }

    impl SettingsAdapter for MockSettings {
        fn read_setting(&self, _k: &str, _v: &str) -> Result<String, String> {
            Ok(self.val.lock().unwrap().clone())
        }

        fn write_setting(&self, _k: &str, _v: &str, data: &str) -> Result<(), String> {
            *self.val.lock().unwrap() = data.to_string();
            Ok(())
        }
    }

    #[test]
    fn core_security_components_are_hard_blocked() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let adapter = MockSettings {
            val: Mutex::new("2".to_string()),
        };
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let defender = SettingChange {
            kind: SettingKind::BackgroundService,
            target_name: "WinDefend".to_string(),
            reg_key: r"HKLM\SYSTEM\CurrentControlSet\Services\WinDefend".to_string(),
            reg_value: "Start".to_string(),
            new_data: "4".to_string(),
        };

        let err = apply_setting_change(&db, &backup_mgr, &adapter, sid, &defender).unwrap_err();
        assert!(matches!(err, SettingsError::SecurityComponentProtected(_)));
        assert_eq!(*adapter.val.lock().unwrap(), "2");
    }

    #[test]
    fn parses_reg_query_dword_and_sz_values() {
        let dword_out =
            "\r\nHKEY_LOCAL_MACHINE\\...\r\n    HiberbootEnabled    REG_DWORD    0x1\r\n";
        assert_eq!(parse_reg_query_value(dword_out).as_deref(), Some("1"));

        let sz_out = "\r\nHKEY_CURRENT_USER\\Control Panel\\Desktop\r\n    MenuShowDelay    REG_SZ    400\r\n";
        assert_eq!(parse_reg_query_value(sz_out).as_deref(), Some("400"));
    }

    #[test]
    fn non_security_setting_applies_with_backup_and_rollback() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let adapter = MockSettings {
            val: Mutex::new("1".to_string()),
        };
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let telemetry = SettingChange {
            kind: SettingKind::PrivacyTelemetry,
            target_name: "DiagnosticTelemetryBasic".to_string(),
            reg_key: r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection".to_string(),
            reg_value: "AllowTelemetry".to_string(),
            new_data: "0".to_string(),
        };

        let aid = apply_setting_change(&db, &backup_mgr, &adapter, sid, &telemetry).unwrap();
        assert_eq!(*adapter.val.lock().unwrap(), "0");

        let outcome = rollback_setting_change(&db, &backup_mgr, &adapter, aid).unwrap();
        assert!(matches!(outcome, RollbackOutcome::RolledBack { .. }));
        assert_eq!(*adapter.val.lock().unwrap(), "1");
    }

    #[test]
    fn reg_type_for_setting_selects_sz_and_dword_accurately() {
        assert_eq!(reg_type_for_setting("MenuShowDelay", "50"), "REG_SZ");
        assert_eq!(reg_type_for_setting("AutoEndTasks", "1"), "REG_SZ");
        assert_eq!(reg_type_for_setting("MouseSpeed", "0"), "REG_SZ");
        assert_eq!(reg_type_for_setting("Flags", "506"), "REG_SZ");
        assert_eq!(reg_type_for_setting("AllowTelemetry", "0"), "REG_DWORD");
    }
}
