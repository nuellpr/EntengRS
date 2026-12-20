use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use sysinfo::{Disks, System};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DiagnosticsError {
    #[error("gagal mengumpulkan metrik sistem: {0}")]
    CollectionFailed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CpuMetrics {
    pub usage_percent: f32,
    pub logical_cores: usize,
    pub brand: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MemoryMetrics {
    pub total_mb: u64,
    pub used_mb: u64,
    pub available_mb: u64,
    pub usage_percent: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiskMetrics {
    pub mount_point: String,
    pub total_gb: f64,
    pub available_gb: f64,
    pub free_percent: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum StartupSource {
    RegistryCurrentUser,
    RegistryLocalMachine,
    StartupFolder,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub source: StartupSource,
    pub location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UwpAppInfo {
    pub name: String,
    pub package_full_name: String,
    pub publisher: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemIssueHint {
    pub code: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SystemSnapshot {
    pub collected_at: DateTime<Utc>,
    pub os_version: String,
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    pub disks: Vec<DiskMetrics>,
    pub process_count: usize,
    pub startup_entries: Vec<StartupEntry>,
    pub uwp_apps: Vec<UwpAppInfo>,
    pub issue_hints: Vec<SystemIssueHint>,
}

pub trait DiagnosticsCollector: Send + Sync {
    fn collect(&self) -> Result<SystemSnapshot, DiagnosticsError>;
}

#[derive(Debug, Default, Clone)]
pub struct WindowsDiagnosticsCollector;

impl DiagnosticsCollector for WindowsDiagnosticsCollector {
    fn collect(&self) -> Result<SystemSnapshot, DiagnosticsError> {
        let mut sys = System::new_all();
        sys.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        sys.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::All,
            true,
            sysinfo::ProcessRefreshKind::nothing(),
        );

        let cpu_usage = sys.global_cpu_usage();
        let logical_cores = sys.cpus().len().max(1);
        let brand = sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "Unknown CPU".to_string());

        let total_mb = sys.total_memory() / (1024 * 1024);
        let used_mb = sys.used_memory() / (1024 * 1024);
        let available_mb = sys.available_memory() / (1024 * 1024);
        let mem_pct = if total_mb > 0 {
            (used_mb as f32 / total_mb as f32) * 100.0
        } else {
            0.0
        };

        let disks_info = Disks::new_with_refreshed_list();
        let disks: Vec<DiskMetrics> = disks_info
            .iter()
            .filter(|d| d.total_space() > 0)
            .map(|d| {
                let total = d.total_space() as f64;
                let avail = d.available_space() as f64;
                DiskMetrics {
                    mount_point: d.mount_point().to_string_lossy().to_string(),
                    total_gb: total / 1_073_741_824.0,
                    available_gb: avail / 1_073_741_824.0,
                    free_percent: ((avail / total) * 100.0) as f32,
                }
            })
            .collect();

        let startup_entries = collect_startup_entries();
        let uwp_apps = collect_uwp_apps();
        let process_count = sys.processes().len();

        let mut snapshot = SystemSnapshot {
            collected_at: Utc::now(),
            os_version: System::long_os_version().unwrap_or_else(|| "Windows".to_string()),
            cpu: CpuMetrics {
                usage_percent: cpu_usage,
                logical_cores,
                brand,
            },
            memory: MemoryMetrics {
                total_mb,
                used_mb,
                available_mb,
                usage_percent: mem_pct,
            },
            disks,
            process_count,
            startup_entries,
            uwp_apps,
            issue_hints: Vec::new(),
        };
        snapshot.issue_hints = detect_issue_hints(&snapshot);
        Ok(snapshot)
    }
}

/// Lightweight collector for before/after optimization metrics: memory, process count and
/// disks only — no PowerShell/registry inventory scans, so it can run around presets cheaply.
#[derive(Debug, Default, Clone)]
pub struct SystemMetricsCollector;

impl DiagnosticsCollector for SystemMetricsCollector {
    fn collect(&self) -> Result<SystemSnapshot, DiagnosticsError> {
        let mut sys = System::new();
        sys.refresh_memory();
        sys.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::All,
            true,
            sysinfo::ProcessRefreshKind::nothing(),
        );

        let total_mb = sys.total_memory() / (1024 * 1024);
        let used_mb = sys.used_memory() / (1024 * 1024);
        let available_mb = sys.available_memory() / (1024 * 1024);
        let mem_pct = if total_mb > 0 {
            (used_mb as f32 / total_mb as f32) * 100.0
        } else {
            0.0
        };

        let disks_info = Disks::new_with_refreshed_list();
        let disks: Vec<DiskMetrics> = disks_info
            .iter()
            .filter(|d| d.total_space() > 0)
            .map(|d| {
                let total = d.total_space() as f64;
                let avail = d.available_space() as f64;
                DiskMetrics {
                    mount_point: d.mount_point().to_string_lossy().to_string(),
                    total_gb: total / 1_073_741_824.0,
                    available_gb: avail / 1_073_741_824.0,
                    free_percent: ((avail / total) * 100.0) as f32,
                }
            })
            .collect();

        let logical_cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);

        Ok(SystemSnapshot {
            collected_at: Utc::now(),
            os_version: System::long_os_version().unwrap_or_else(|| "Windows".to_string()),
            cpu: CpuMetrics {
                usage_percent: 0.0,
                logical_cores,
                brand: "System".to_string(),
            },
            memory: MemoryMetrics {
                total_mb,
                used_mb,
                available_mb,
                usage_percent: mem_pct,
            },
            disks,
            process_count: sys.processes().len(),
            startup_entries: Vec::new(),
            uwp_apps: Vec::new(),
            issue_hints: Vec::new(),
        })
    }
}

pub fn detect_issue_hints(snapshot: &SystemSnapshot) -> Vec<SystemIssueHint> {
    let mut hints = Vec::new();
    if snapshot.memory.usage_percent >= 80.0 {
        hints.push(SystemIssueHint {
            code: "HIGH_RAM_USAGE".to_string(),
            description: format!(
                "Penggunaan RAM tinggi ({:.1}%).",
                snapshot.memory.usage_percent
            ),
        });
    }
    if snapshot.disks.iter().any(|d| d.free_percent < 15.0) {
        hints.push(SystemIssueHint {
            code: "LOW_DISK_SPACE".to_string(),
            description: "Ruang disk kosong di bawah 15%.".to_string(),
        });
    }
    if snapshot.startup_entries.len() >= 6 {
        hints.push(SystemIssueHint {
            code: "MANY_STARTUP_ITEMS".to_string(),
            description: format!(
                "Ditemukan {} item startup yang dapat memperlambat boot.",
                snapshot.startup_entries.len()
            ),
        });
    }
    hints
}

pub fn collect_startup_entries() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    entries.extend(query_run_key(
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        StartupSource::RegistryCurrentUser,
    ));
    entries.extend(query_run_key(
        r"HKLM\Software\Microsoft\Windows\CurrentVersion\Run",
        StartupSource::RegistryLocalMachine,
    ));
    if let Ok(appdata) = std::env::var("APPDATA") {
        let user_startup = PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup");
        entries.extend(scan_startup_folder(&user_startup));
    }
    entries
}

fn query_run_key(key: &str, source: StartupSource) -> Vec<StartupEntry> {
    let output = Command::new("reg.exe").args(["query", key]).output();
    match output {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            parse_reg_query_output(&text, key, source)
        }
        _ => Vec::new(),
    }
}

pub fn parse_reg_query_output(stdout: &str, key: &str, source: StartupSource) -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("HKEY_") {
            continue;
        }
        if let Some((name, rest)) = split_reg_line(trimmed) {
            entries.push(StartupEntry {
                name,
                command: rest,
                source: source.clone(),
                location: key.to_string(),
            });
        }
    }
    entries
}

fn split_reg_line(line: &str) -> Option<(String, String)> {
    for reg_type in ["REG_SZ", "REG_EXPAND_SZ"] {
        if let Some(idx) = line.find(reg_type) {
            let name = line[..idx].trim();
            let value = line[idx + reg_type.len()..].trim();
            if !name.is_empty() && !value.is_empty() {
                return Some((name.to_string(), value.to_string()));
            }
        }
    }
    None
}

fn scan_startup_folder(dir: &std::path::Path) -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return entries;
    };
    for item in read_dir.flatten() {
        let path = item.path();
        if path.is_file() {
            let name = item.file_name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            entries.push(StartupEntry {
                name,
                command: path.to_string_lossy().to_string(),
                source: StartupSource::StartupFolder,
                location: dir.to_string_lossy().to_string(),
            });
        }
    }
    entries
}

pub fn collect_uwp_apps() -> Vec<UwpAppInfo> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-AppxPackage | Select-Object Name,PackageFullName,Publisher | ConvertTo-Json -Compress",
        ])
        .output();

    match output {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            parse_appx_json(&text)
        }
        _ => Vec::new(),
    }
}

#[derive(Deserialize)]
struct RawAppx {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "PackageFullName", default)]
    package_full_name: String,
    #[serde(rename = "Publisher", default)]
    publisher: String,
}

pub fn parse_appx_json(raw: &str) -> Vec<UwpAppInfo> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<RawAppx>>(trimmed)
            .unwrap_or_default()
            .into_iter()
            .filter(|a| !a.name.is_empty())
            .map(|a| UwpAppInfo {
                name: a.name,
                package_full_name: a.package_full_name,
                publisher: a.publisher,
            })
            .collect()
    } else if let Ok(single) = serde_json::from_str::<RawAppx>(trimmed) {
        if single.name.is_empty() {
            Vec::new()
        } else {
            vec![UwpAppInfo {
                name: single.name,
                package_full_name: single.package_full_name,
                publisher: single.publisher,
            }]
        }
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_reg_query_run_entries() {
        let sample = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\r\n    OneDrive    REG_SZ    \"C:\\OneDrive.exe\" /background\r\n    MyTool    REG_EXPAND_SZ    %LOCALAPPDATA%\\MyTool.exe\r\n";
        let parsed = parse_reg_query_output(
            sample,
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            StartupSource::RegistryCurrentUser,
        );
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name, "OneDrive");
        assert_eq!(parsed[1].name, "MyTool");
    }

    #[test]
    fn parses_appx_json_array_and_single_object() {
        let arr = r#"[{"Name":"Microsoft.BingNews","PackageFullName":"Microsoft.BingNews_1.0_x64","Publisher":"CN=Microsoft"}]"#;
        assert_eq!(parse_appx_json(arr).len(), 1);

        let single = r#"{"Name":"Microsoft.ZuneVideo","PackageFullName":"Microsoft.ZuneVideo_1.0_x64","Publisher":"CN=Microsoft"}"#;
        let one = parse_appx_json(single);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].name, "Microsoft.ZuneVideo");
    }

    #[test]
    fn live_windows_collector_collects_snapshot_read_only() {
        let collector = WindowsDiagnosticsCollector;
        let snap = collector.collect().expect("collect snapshot");
        assert!(snap.memory.total_mb > 0);
        assert!(snap.cpu.logical_cores >= 1);
        assert!(!snap.disks.is_empty());
    }
}
