use serde::{Deserialize, Serialize};

use crate::i18n::{tr, tr_args};
use crate::ui::preferences::Language;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ActionCategory {
    Repair,
    Lightener,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RecoveryMode {
    DirectRollback,
    WindowsRecoveryGuided,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BackupKind {
    RestorePoint,
    Registry,
    Config,
    Quarantine,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TargetArch {
    X64,
    Arm64,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActionSpec {
    pub key: String,
    pub title: String,
    pub description: String,
    pub category: ActionCategory,
    pub phase: u8,
    pub mutates_system: bool,
    pub requires_uac: bool,
    pub may_require_reboot: bool,
    pub recovery_mode: RecoveryMode,
    pub required_backups: Vec<BackupKind>,
    pub required_tools: Vec<String>,
    pub min_windows_build: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowsCapabilities {
    pub os_build: u32,
    pub is_64bit: bool,
    pub arch: TargetArch,
    pub available_tools: Vec<String>,
}

impl WindowsCapabilities {
    pub fn detect_current() -> Self {
        let arch = match std::env::consts::ARCH {
            "x86_64" => TargetArch::X64,
            "aarch64" => TargetArch::Arm64,
            _ => TargetArch::Unsupported,
        };
        let mut available_tools = Vec::new();
        for tool in [
            "sfc.exe",
            "DISM.exe",
            "chkdsk.exe",
            "reg.exe",
            "ipconfig.exe",
            "netsh.exe",
            "powershell.exe",
        ] {
            if tool_exists_in_system(tool) {
                available_tools.push(tool.to_string());
            }
        }
        Self {
            os_build: detect_windows_build(),
            is_64bit: cfg!(target_pointer_width = "64"),
            arch,
            available_tools,
        }
    }
}

pub fn detect_windows_build() -> u32 {
    #[cfg(windows)]
    {
        if let Ok(out) = std::process::Command::new("reg.exe")
            .args([
                "query",
                r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                "/v",
                "CurrentBuildNumber",
            ])
            .output()
        {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for line in stdout.lines() {
                    if line.contains("CurrentBuildNumber") {
                        if let Some(val) = line.split_whitespace().last() {
                            if let Ok(build) = val.parse::<u32>() {
                                return build;
                            }
                        }
                    }
                }
            }
        }
    }
    19045
}

fn tool_exists_in_system(tool: &str) -> bool {
    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    std::path::Path::new(&sys_root)
        .join("System32")
        .join(tool)
        .exists()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CapabilityResult {
    pub supported: bool,
    pub reason: Option<String>,
}

pub fn validate_capability(
    spec: &ActionSpec,
    caps: &WindowsCapabilities,
    lang: Language,
) -> CapabilityResult {
    if !caps.is_64bit || caps.arch == TargetArch::Unsupported {
        return CapabilityResult {
            supported: false,
            reason: Some(tr(lang, "cap.reason_64bit")),
        };
    }
    if caps.os_build < spec.min_windows_build {
        return CapabilityResult {
            supported: false,
            reason: Some(tr_args(
                lang,
                "cap.reason_build",
                &[
                    ("min", &spec.min_windows_build.to_string()),
                    ("detected", &caps.os_build.to_string()),
                ],
            )),
        };
    }
    for tool in &spec.required_tools {
        if !caps
            .available_tools
            .iter()
            .any(|t| t.eq_ignore_ascii_case(tool))
        {
            return CapabilityResult {
                supported: false,
                reason: Some(tr_args(lang, "cap.reason_tool", &[("tool", tool)])),
            };
        }
    }
    CapabilityResult {
        supported: true,
        reason: None,
    }
}

#[derive(Debug, Clone)]
pub struct ActionCatalog {
    specs: Vec<ActionSpec>,
}

impl Default for ActionCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionCatalog {
    pub fn new() -> Self {
        // Windows 10 1903 = build 18362
        const MIN_BUILD: u32 = 18362;
        Self {
            specs: vec![
                ActionSpec {
                    key: "repair.sfc".to_string(),
                    title: "SFC /scannow".to_string(),
                    description: "Memeriksa dan memperbaiki integritas file sistem Windows.".to_string(),
                    category: ActionCategory::Repair,
                    phase: 1,
                    mutates_system: true,
                    requires_uac: true,
                    may_require_reboot: true,
                    recovery_mode: RecoveryMode::WindowsRecoveryGuided,
                    required_backups: vec![BackupKind::RestorePoint],
                    required_tools: vec!["sfc.exe".to_string()],
                    min_windows_build: MIN_BUILD,
                },
                ActionSpec {
                    key: "repair.dism".to_string(),
                    title: "DISM /RestoreHealth".to_string(),
                    description: "Memperbaiki komponen image Windows melalui DISM.".to_string(),
                    category: ActionCategory::Repair,
                    phase: 1,
                    mutates_system: true,
                    requires_uac: true,
                    may_require_reboot: true,
                    recovery_mode: RecoveryMode::WindowsRecoveryGuided,
                    required_backups: vec![BackupKind::RestorePoint],
                    required_tools: vec!["DISM.exe".to_string()],
                    min_windows_build: MIN_BUILD,
                },
                ActionSpec {
                    key: "repair.chkdsk_readonly".to_string(),
                    title: "CHKDSK (Baca-Saja)".to_string(),
                    description: "Memeriksa kondisi sistem file disk tanpa memodifikasi volume.".to_string(),
                    category: ActionCategory::Repair,
                    phase: 1,
                    mutates_system: false,
                    requires_uac: true,
                    may_require_reboot: false,
                    recovery_mode: RecoveryMode::WindowsRecoveryGuided,
                    required_backups: vec![],
                    required_tools: vec!["chkdsk.exe".to_string()],
                    min_windows_build: MIN_BUILD,
                },
                ActionSpec {
                    key: "lightener.startup".to_string(),
                    title: "Manajemen Startup & Tugas Terjadwal".to_string(),
                    description: "Menonaktifkan entri startup atau tugas terjadwal yang membebani boot.".to_string(),
                    category: ActionCategory::Lightener,
                    phase: 2,
                    mutates_system: true,
                    requires_uac: false,
                    may_require_reboot: false,
                    recovery_mode: RecoveryMode::DirectRollback,
                    required_backups: vec![BackupKind::Registry, BackupKind::Config],
                    required_tools: vec!["reg.exe".to_string()],
                    min_windows_build: MIN_BUILD,
                },
                ActionSpec {
                    key: "lightener.cleanup".to_string(),
                    title: "Pembersihan File via Karantina".to_string(),
                    description: "Memindahkan file temp, cache update, browser/shader, dan log lama ke karantina.".to_string(),
                    category: ActionCategory::Lightener,
                    phase: 2,
                    mutates_system: true,
                    requires_uac: false,
                    may_require_reboot: false,
                    recovery_mode: RecoveryMode::DirectRollback,
                    required_backups: vec![BackupKind::Quarantine],
                    required_tools: vec![],
                    min_windows_build: MIN_BUILD,
                },
                ActionSpec {
                    key: "lightener.appx".to_string(),
                    title: "Debloat Aplikasi UWP".to_string(),
                    description: "Menghapus aplikasi bawaan opsional dengan verifikasi jalur pemulihan.".to_string(),
                    category: ActionCategory::Lightener,
                    phase: 3,
                    mutates_system: true,
                    requires_uac: true,
                    may_require_reboot: false,
                    recovery_mode: RecoveryMode::DirectRollback,
                    required_backups: vec![BackupKind::Config, BackupKind::RestorePoint],
                    required_tools: vec!["powershell.exe".to_string()],
                    min_windows_build: MIN_BUILD,
                },
                ActionSpec {
                    key: "repair.windows_update".to_string(),
                    title: "Pemulihan Windows Update".to_string(),
                    description: "Menghentikan layanan update, mencadangkan SoftwareDistribution & Catroot2, lalu memulai ulang.".to_string(),
                    category: ActionCategory::Repair,
                    phase: 3,
                    mutates_system: true,
                    requires_uac: true,
                    may_require_reboot: true,
                    recovery_mode: RecoveryMode::DirectRollback,
                    required_backups: vec![BackupKind::Config],
                    required_tools: vec![],
                    min_windows_build: MIN_BUILD,
                },
                ActionSpec {
                    key: "repair.network".to_string(),
                    title: "Perbaikan Jaringan".to_string(),
                    description: "Flush DNS serta reset Winsock dan TCP/IP dengan pelacakan kebutuhan reboot.".to_string(),
                    category: ActionCategory::Repair,
                    phase: 3,
                    mutates_system: true,
                    requires_uac: true,
                    may_require_reboot: true,
                    recovery_mode: RecoveryMode::WindowsRecoveryGuided,
                    required_backups: vec![BackupKind::Config],
                    required_tools: vec!["ipconfig.exe".to_string(), "netsh.exe".to_string()],
                    min_windows_build: MIN_BUILD,
                },
                ActionSpec {
                    key: "lightener.settings".to_string(),
                    title: "Penyesuaian Layanan, Efek Visual & Privasi".to_string(),
                    description: "Menyesuaikan layanan non-inti, efek visual, dan telemetri secara reversible.".to_string(),
                    category: ActionCategory::Lightener,
                    phase: 4,
                    mutates_system: true,
                    requires_uac: true,
                    may_require_reboot: false,
                    recovery_mode: RecoveryMode::DirectRollback,
                    required_backups: vec![BackupKind::Registry],
                    required_tools: vec!["reg.exe".to_string()],
                    min_windows_build: MIN_BUILD,
                },
                ActionSpec {
                    key: "repair.shell".to_string(),
                    title: "Perbaikan Explorer, Taskbar, Store & Cache Shell".to_string(),
                    description: "Membangun ulang cache ikon/thumbnail dan memulihkan komponen shell Windows.".to_string(),
                    category: ActionCategory::Repair,
                    phase: 4,
                    mutates_system: true,
                    requires_uac: false,
                    may_require_reboot: false,
                    recovery_mode: RecoveryMode::DirectRollback,
                    required_backups: vec![BackupKind::Quarantine],
                    required_tools: vec![],
                    min_windows_build: MIN_BUILD,
                },
            ],
        }
    }

    pub fn all(&self) -> &[ActionSpec] {
        &self.specs
    }

    pub fn get(&self, key: &str) -> Option<&ActionSpec> {
        self.specs.iter().find(|s| s.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mutating_action_declares_backup_contract() {
        let catalog = ActionCatalog::new();
        for spec in catalog.all() {
            if spec.mutates_system {
                assert!(
                    !spec.required_backups.is_empty(),
                    "mutating action {} must require at least one backup",
                    spec.key
                );
            }
        }
    }

    #[test]
    fn capability_validation_rejects_old_windows_and_32bit() {
        let catalog = ActionCatalog::new();
        let sfc = catalog.get("repair.sfc").unwrap();

        let old_win = WindowsCapabilities {
            os_build: 17763,
            is_64bit: true,
            arch: TargetArch::X64,
            available_tools: vec!["sfc.exe".to_string()],
        };
        let res_old = validate_capability(sfc, &old_win, Language::Id);
        assert!(!res_old.supported);
        assert!(res_old.reason.is_some());

        let win32 = WindowsCapabilities {
            os_build: 19045,
            is_64bit: false,
            arch: TargetArch::Unsupported,
            available_tools: vec!["sfc.exe".to_string()],
        };
        assert!(!validate_capability(sfc, &win32, Language::Id).supported);

        let arm64 = WindowsCapabilities {
            os_build: 22631,
            is_64bit: true,
            arch: TargetArch::Arm64,
            available_tools: vec!["sfc.exe".to_string()],
        };
        assert!(validate_capability(sfc, &arm64, Language::Id).supported);
    }
}
