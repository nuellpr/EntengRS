use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::actions::BackupKind;
use crate::db::{Database, DbError};
use crate::recovery::{BackupError, BackupManager, BackupSpec};

/// Packages that are required for Windows to stay functional or secure and must never
/// be removed through debloat.
pub const PROTECTED_PACKAGE_PREFIXES: &[&str] = &[
    "Microsoft.WindowsStore",
    "Microsoft.StorePurchaseApp",
    "Microsoft.Services.Store.Engagement",
    "Microsoft.DesktopAppInstaller",
    "Microsoft.SecHealthUI",
    "Microsoft.Windows.ShellExperienceHost",
    "Microsoft.Windows.StartMenuExperienceHost",
    "Microsoft.UI.Xaml",
    "Microsoft.VCLibs",
    "Microsoft.NET.Native",
    "Microsoft.WindowsAppRuntime",
    "Microsoft.AAD.BrokerPlugin",
    "Microsoft.AccountsControl",
    "Microsoft.LockApp",
    "Microsoft.CredDialogHost",
    "Microsoft.ECApp",
    "Microsoft.Windows.SecureAssessmentBrowser",
    "Microsoft.Windows.ContentDeliveryManager",
    "Microsoft.AsyncTextService",
    "Microsoft.BioEnrollment",
    "Microsoft.Windows.OOBENetworkCaptivePortal",
    "Microsoft.Windows.OOBENetworkConnectionFlow",
    "Microsoft.Windows.ParentalControls",
    "Microsoft.XGpuEjectDialog",
    "Microsoft.Windows.CBSPreview",
    "Microsoft.Windows.Client.CBS",
    "Microsoft.Windows.CloudExperienceHost",
    "Microsoft.PPIProjection",
];

/// Optional bloat packages that are validated as safe to remove with the current
/// manifest-based recovery path.
pub const SAFE_DEBLOAT_PREFIXES: &[&str] = &[
    "Microsoft.BingNews",
    "Microsoft.BingWeather",
    "Microsoft.GetHelp",
    "Microsoft.Getstarted",
    "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.MixedReality.Portal",
    "Microsoft.People",
    "Microsoft.SkypeApp",
    "Microsoft.Xbox.TCUI",
    "Microsoft.XboxApp",
    "Microsoft.XboxGameOverlay",
    "Microsoft.XboxGamingOverlay",
    "Microsoft.XboxSpeechToTextOverlay",
    "Microsoft.ZuneMusic",
    "Microsoft.ZuneVideo",
    "Clipchamp.Clipchamp",
    "MicrosoftTeams",
    "Microsoft.WindowsFeedbackHub",
    "Microsoft.MicrosoftOfficeHub",
    "Microsoft.Microsoft3DViewer",
    "Microsoft.Print3D",
    "Microsoft.WindowsMaps",
];

pub fn is_protected_package(name: &str) -> bool {
    PROTECTED_PACKAGE_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

pub fn is_safe_debloat_package(name: &str) -> bool {
    SAFE_DEBLOAT_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

#[derive(Debug, Error)]
pub enum AppxError {
    #[error("pemulihan paket UWP tidak terverifikasi untuk '{0}'; penghapusan diblokir")]
    RecoveryUnavailable(String),
    #[error("paket '{0}' adalah komponen sistem yang dilindungi dan tidak boleh dihapus")]
    ProtectedPackage(String),
    #[error("paket '{0}' bukan kategori debloat Aman; diperlukan kategori Lanjutan")]
    CategoryNotAllowed(String),
    #[error("kesalahan eksekusi Appx: {0}")]
    Execution(String),
    #[error("kesalahan cadangan: {0}")]
    Backup(#[from] BackupError),
    #[error("kesalahan database: {0}")]
    Db(#[from] DbError),
    #[error("kesalahan serialisasi: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AppxCategory {
    Safe,
    Advanced,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppxPackageEntry {
    pub name: String,
    pub package_full_name: String,
    pub category: AppxCategory,
    pub install_manifest_path: Option<String>,
}

pub trait AppxAdapter: Send + Sync {
    fn verify_recovery_available(&self, pkg: &AppxPackageEntry) -> Result<String, String>;
    fn remove_package(&self, pkg: &AppxPackageEntry) -> Result<(), String>;
    fn reinstall_package(&self, manifest_locator: &str) -> Result<(), String>;
}

#[derive(Debug, Default, Clone)]
pub struct WindowsAppxAdapter;

impl AppxAdapter for WindowsAppxAdapter {
    fn verify_recovery_available(&self, pkg: &AppxPackageEntry) -> Result<String, String> {
        if let Some(manifest) = &pkg.install_manifest_path {
            if std::path::Path::new(manifest).exists() {
                return Ok(manifest.clone());
            }
        }
        let safe_name = pkg.name.replace('\'', "");
        let cmd = format!(
            "Get-AppxPackage -Name '{safe_name}' | Select-Object -First 1 -ExpandProperty InstallLocation"
        );
        if let Ok(out) = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .output()
        {
            if out.status.success() {
                let loc = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !loc.is_empty() {
                    let manifest_path = std::path::Path::new(&loc).join("AppxManifest.xml");
                    if manifest_path.exists() {
                        return Ok(manifest_path.to_string_lossy().to_string());
                    }
                }
            }
        }
        Err("AppxManifest.xml tidak ditemukan untuk pemulihan langsung".to_string())
    }

    fn remove_package(&self, pkg: &AppxPackageEntry) -> Result<(), String> {
        let safe_full = pkg.package_full_name.replace('\'', "");
        let cmd = format!("Remove-AppxPackage -Package '{safe_full}'");
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).to_string())
        }
    }

    fn reinstall_package(&self, manifest_locator: &str) -> Result<(), String> {
        let safe_path = manifest_locator.replace('\'', "");
        let cmd = format!("Add-AppxPackage -DisableDevelopmentMode -Register '{safe_path}'");
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).to_string())
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AppxBackupPayload {
    package: AppxPackageEntry,
    recovery_locator: String,
}

pub fn debloat_appx_package(
    db: &Database,
    backup_mgr: &BackupManager,
    adapter: &dyn AppxAdapter,
    session_id: i64,
    pkg: &AppxPackageEntry,
) -> Result<i64, AppxError> {
    if is_protected_package(&pkg.name) {
        return Err(AppxError::ProtectedPackage(pkg.name.clone()));
    }
    if pkg.category == AppxCategory::Safe && !is_safe_debloat_package(&pkg.name) {
        return Err(AppxError::CategoryNotAllowed(pkg.name.clone()));
    }

    let recovery_locator = adapter
        .verify_recovery_available(pkg)
        .map_err(|_| AppxError::RecoveryUnavailable(pkg.name.clone()))?;

    let payload = serde_json::to_string(&AppxBackupPayload {
        package: pkg.clone(),
        recovery_locator,
    })?;

    let action_id = db.record_action_start_tx(
        session_id,
        "lightener.appx",
        &payload,
        &format!(
            "Menghapus paket UWP '{}' (kategori {:?})",
            pkg.name, pkg.category
        ),
    )?;

    let outcome: Result<(), AppxError> = (|| {
        backup_mgr.ensure_mandatory_backups(
            db,
            action_id,
            &[BackupKind::Config, BackupKind::RestorePoint],
            &BackupSpec {
                action_key: "lightener.appx",
                target: &pkg.package_full_name,
                payload: &payload,
                expected_post_state: Some("removed"),
            },
        )?;
        adapter.remove_package(pkg).map_err(AppxError::Execution)?;
        Ok(())
    })();

    match outcome {
        Ok(()) => {
            db.update_action_status(action_id, "succeeded", Some(r#"{"state":"removed"}"#))?;
            db.append_event(
                action_id,
                "info",
                &format!(
                    "Paket UWP '{}' dihapus dengan jalur pemulihan tersimpan.",
                    pkg.name
                ),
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

pub fn restore_appx_package(
    db: &Database,
    backup_mgr: &BackupManager,
    adapter: &dyn AppxAdapter,
    action_id: i64,
) -> Result<(), AppxError> {
    let backups = db.list_backups_for_action(action_id)?;
    let cfg = backups
        .iter()
        .find(|b| b.kind == "config" && b.status == "verified")
        .ok_or_else(|| {
            AppxError::RecoveryUnavailable("cadangan konfigurasi UWP tidak ditemukan".to_string())
        })?;

    let artifact = backup_mgr.load_artifact(&cfg.locator)?;
    let payload: AppxBackupPayload = serde_json::from_str(&artifact.payload)?;
    adapter
        .reinstall_package(&payload.recovery_locator)
        .map_err(AppxError::Execution)?;

    db.update_backup_status(cfg.id, "used")?;
    db.update_action_status(action_id, "rolled_back", None)?;
    db.append_event(
        action_id,
        "info",
        &format!(
            "Paket UWP '{}' berhasil dipasang ulang.",
            payload.package.name
        ),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::RestorePointProvider;
    use std::sync::Mutex;

    struct OkRp;
    impl RestorePointProvider for OkRp {
        fn create_restore_point(&self, _: &str) -> Result<String, String> {
            Ok("RP-APPX-1".to_string())
        }
    }

    struct MockAppx {
        installed: Mutex<bool>,
    }

    impl AppxAdapter for MockAppx {
        fn verify_recovery_available(&self, pkg: &AppxPackageEntry) -> Result<String, String> {
            pkg.install_manifest_path
                .clone()
                .ok_or_else(|| "missing manifest".to_string())
        }

        fn remove_package(&self, _pkg: &AppxPackageEntry) -> Result<(), String> {
            *self.installed.lock().unwrap() = false;
            Ok(())
        }

        fn reinstall_package(&self, _manifest_locator: &str) -> Result<(), String> {
            *self.installed.lock().unwrap() = true;
            Ok(())
        }
    }

    #[test]
    fn blocks_debloat_when_recovery_is_unavailable() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let adapter = MockAppx {
            installed: Mutex::new(true),
        };
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let pkg = AppxPackageEntry {
            name: "Microsoft.UnknownApp".to_string(),
            package_full_name: "Microsoft.UnknownApp_1.0_x64".to_string(),
            category: AppxCategory::Advanced,
            install_manifest_path: None,
        };

        let err = debloat_appx_package(&db, &backup_mgr, &adapter, sid, &pkg).unwrap_err();
        assert!(matches!(err, AppxError::RecoveryUnavailable(_)));
        assert!(*adapter.installed.lock().unwrap());
    }

    #[test]
    fn debloat_and_restore_succeed_when_recovery_verified() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let adapter = MockAppx {
            installed: Mutex::new(true),
        };
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let pkg = AppxPackageEntry {
            name: "Microsoft.BingNews".to_string(),
            package_full_name: "Microsoft.BingNews_1.0_x64".to_string(),
            category: AppxCategory::Safe,
            install_manifest_path: Some(
                r"C:\Program Files\WindowsApps\BingNews\AppxManifest.xml".to_string(),
            ),
        };

        let aid = debloat_appx_package(&db, &backup_mgr, &adapter, sid, &pkg).unwrap();
        assert!(!*adapter.installed.lock().unwrap());

        restore_appx_package(&db, &backup_mgr, &adapter, aid).unwrap();
        assert!(*adapter.installed.lock().unwrap());
        assert_eq!(db.get_action(aid).unwrap().unwrap().status, "rolled_back");
    }

    #[test]
    fn blocks_protected_and_non_safe_packages_before_touching_system() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let adapter = MockAppx {
            installed: Mutex::new(true),
        };
        let sid = db.create_session("lightener", "running", "{}").unwrap();

        let protected = AppxPackageEntry {
            name: "Microsoft.SecHealthUI".to_string(),
            package_full_name: "Microsoft.SecHealthUI_1.0_x64".to_string(),
            category: AppxCategory::Safe,
            install_manifest_path: Some(r"C:\WindowsApps\SecHealthUI\AppxManifest.xml".to_string()),
        };
        let err = debloat_appx_package(&db, &backup_mgr, &adapter, sid, &protected).unwrap_err();
        assert!(matches!(err, AppxError::ProtectedPackage(_)));
        assert!(*adapter.installed.lock().unwrap());

        let non_safe = AppxPackageEntry {
            name: "Microsoft.WindowsNotepad".to_string(),
            package_full_name: "Microsoft.WindowsNotepad_1.0_x64".to_string(),
            category: AppxCategory::Safe,
            install_manifest_path: Some(r"C:\WindowsApps\Notepad\AppxManifest.xml".to_string()),
        };
        let err = debloat_appx_package(&db, &backup_mgr, &adapter, sid, &non_safe).unwrap_err();
        assert!(matches!(err, AppxError::CategoryNotAllowed(_)));
        assert!(*adapter.installed.lock().unwrap());
        assert!(db.list_actions_for_session(sid).unwrap().is_empty());
    }
}
