use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::i18n::{tr, tr_args};
use crate::ui::preferences::Language;
use crate::windows::{CommandRunner, ElevationError};

#[derive(Debug, Error)]
pub enum DnsError {
    #[error("alamat IPv4 DNS tidak valid: {0}")]
    InvalidIp(String),
    #[error("kesalahan eksekusi DNS: {0}")]
    Command(#[from] ElevationError),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DnsProvider {
    pub id: String,
    pub name: String,
    pub primary: String,
    pub secondary: String,
    pub description: String,
    pub features: Vec<String>,
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DnsPingResult {
    pub id: String,
    pub name: String,
    pub primary: String,
    pub latency_ms: Option<u64>,
    pub reachable: bool,
}

pub fn preset_dns_providers() -> Vec<DnsProvider> {
    vec![
        DnsProvider {
            id: "cloudflare".to_string(),
            name: "Cloudflare".to_string(),
            primary: "1.1.1.1".to_string(),
            secondary: "1.0.0.1".to_string(),
            description: "Cepat, fokus privasi, dan respons DNS terendah secara global."
                .to_string(),
            features: vec![
                "Fast".to_string(),
                "Privacy".to_string(),
                "Security".to_string(),
            ],
            recommended: true,
        },
        DnsProvider {
            id: "google".to_string(),
            name: "Google Public DNS".to_string(),
            primary: "8.8.8.8".to_string(),
            secondary: "8.8.4.4".to_string(),
            description: "DNS stabil dan andal dengan jaringan anycast luas.".to_string(),
            features: vec!["Reliable".to_string(), "Anycast".to_string()],
            recommended: false,
        },
        DnsProvider {
            id: "quad9".to_string(),
            name: "Quad9".to_string(),
            primary: "9.9.9.9".to_string(),
            secondary: "149.112.112.112".to_string(),
            description: "Pemblokiran domain berbahaya dan perlindungan phishing bawaan."
                .to_string(),
            features: vec!["Threat Block".to_string(), "Privacy".to_string()],
            recommended: false,
        },
        DnsProvider {
            id: "adguard".to_string(),
            name: "AdGuard DNS".to_string(),
            primary: "94.140.14.14".to_string(),
            secondary: "94.140.15.15".to_string(),
            description: "Menyaring iklan dan pelacak tingkat jaringan secara langsung."
                .to_string(),
            features: vec!["Ad-Block".to_string(), "Tracker-Free".to_string()],
            recommended: false,
        },
        DnsProvider {
            id: "opendns".to_string(),
            name: "OpenDNS".to_string(),
            primary: "208.67.222.222".to_string(),
            secondary: "208.67.220.220".to_string(),
            description: "DNS Cisco yang matang untuk kestabilan dan keamanan keluarga."
                .to_string(),
            features: vec!["Cisco".to_string(), "Stable".to_string()],
            recommended: false,
        },
    ]
}

pub fn validate_ipv4(ip: &str) -> Result<Ipv4Addr, DnsError> {
    ip.trim()
        .parse::<Ipv4Addr>()
        .map_err(|_| DnsError::InvalidIp(ip.to_string()))
}

/// Measures TCP port 53 handshake latency for all preset DNS providers and sorts fastest first.
pub fn ping_dns_providers() -> Vec<DnsPingResult> {
    let providers = preset_dns_providers();
    let handles: Vec<_> = providers
        .into_iter()
        .map(|p| {
            std::thread::spawn(move || {
                let latency_ms = measure_dns_tcp_ms(&p.primary);
                DnsPingResult {
                    id: p.id,
                    name: p.name,
                    primary: p.primary,
                    reachable: latency_ms.is_some(),
                    latency_ms,
                }
            })
        })
        .collect();

    let mut results: Vec<DnsPingResult> =
        handles.into_iter().filter_map(|h| h.join().ok()).collect();

    results.sort_by(|a, b| match (a.latency_ms, b.latency_ms) {
        (Some(la), Some(lb)) => la.cmp(&lb),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.name.cmp(&b.name),
    });
    results
}

fn measure_dns_tcp_ms(ip: &str) -> Option<u64> {
    let addr: SocketAddr = format!("{ip}:53").parse().ok()?;
    let start = Instant::now();
    TcpStream::connect_timeout(&addr, Duration::from_millis(900)).ok()?;
    Some(start.elapsed().as_millis().max(1) as u64)
}

pub fn flush_dns_cache(runner: &dyn CommandRunner, lang: Language) -> Result<String, DnsError> {
    let out = runner.run("ipconfig.exe", &["/flushdns".to_string()])?;
    if out.exit_code != 0 {
        return Err(DnsError::Command(ElevationError::ExecutionFailed(
            if out.stderr.trim().is_empty() {
                out.stdout.trim().to_string()
            } else {
                out.stderr.trim().to_string()
            },
        )));
    }
    Ok(tr(lang, "dns.flushed"))
}

pub fn get_current_dns_servers(runner: &dyn CommandRunner) -> Vec<String> {
    let Ok(out) = runner.run(
        "powershell.exe",
        &[
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-Command".to_string(),
            "$up = @(Get-NetAdapter | Where-Object {$_.Status -eq 'Up'} | Select-Object -ExpandProperty ifIndex); if ($up.Count -gt 0) { Get-DnsClientServerAddress -AddressFamily IPv4 | Where-Object {$up -contains $_.InterfaceIndex} | Select-Object -ExpandProperty ServerAddresses }"
                .to_string(),
        ],
    ) else {
        return Vec::new();
    };
    let mut servers = Vec::new();
    for line in out.stdout.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty()
            && validate_ipv4(trimmed).is_ok()
            && !servers.contains(&trimmed.to_string())
        {
            servers.push(trimmed.to_string());
        }
    }
    servers
}

pub fn apply_dns_servers(
    runner: &dyn CommandRunner,
    primary: &str,
    secondary: Option<&str>,
    lang: Language,
) -> Result<String, DnsError> {
    let p = validate_ipv4(primary)?;
    let sec_script = if let Some(s) = secondary.filter(|s| !s.trim().is_empty()) {
        let s_ip = validate_ipv4(s)?;
        format!("'{p}','{s_ip}'")
    } else {
        format!("'{p}'")
    };

    let cmd = format!(
        "Get-NetAdapter | Where-Object {{$_.Status -eq 'Up'}} | ForEach-Object {{ Set-DnsClientServerAddress -InterfaceIndex $_.ifIndex -ServerAddresses @({sec_script}) }}"
    );
    let out = runner.run(
        "powershell.exe",
        &[
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-Command".to_string(),
            cmd,
        ],
    )?;
    if out.exit_code == 0 {
        let _ = flush_dns_cache(runner, lang);
        Ok(tr_args(lang, "dns.applied", &[("primary", &p.to_string())]))
    } else {
        Err(DnsError::Command(ElevationError::ExecutionFailed(
            out.stderr,
        )))
    }
}

pub fn reset_dns_to_dhcp(runner: &dyn CommandRunner, lang: Language) -> Result<String, DnsError> {
    let out = runner.run(
        "powershell.exe",
        &[
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-Command".to_string(),
            "Get-NetAdapter | Where-Object {$_.Status -eq 'Up'} | ForEach-Object { Set-DnsClientServerAddress -InterfaceIndex $_.ifIndex -ResetServerAddresses }"
                .to_string(),
        ],
    )?;
    if out.exit_code == 0 {
        let _ = flush_dns_cache(runner, lang);
        Ok(tr(lang, "dns.dhcp_reset"))
    } else {
        Err(DnsError::Command(ElevationError::ExecutionFailed(
            out.stderr,
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows::CommandOutput;

    #[test]
    fn preset_dns_catalog_contains_five_valid_providers() {
        let list = preset_dns_providers();
        assert_eq!(list.len(), 5);
        for p in &list {
            assert!(validate_ipv4(&p.primary).is_ok());
            assert!(validate_ipv4(&p.secondary).is_ok());
        }
    }

    #[test]
    fn ipv4_validation_rejects_command_injection() {
        assert!(validate_ipv4("1.1.1.1").is_ok());
        assert!(validate_ipv4("1.1.1.1; whoami").is_err());
        assert!(validate_ipv4("not-an-ip").is_err());
    }

    #[test]
    fn current_dns_parser_extracts_unique_valid_ips() {
        struct Mock;
        impl CommandRunner for Mock {
            fn run(&self, _: &str, _: &[String]) -> Result<CommandOutput, ElevationError> {
                Ok(CommandOutput {
                    exit_code: 0,
                    stdout: "1.1.1.1\n1.0.0.1\n1.1.1.1\ninvalid\n".to_string(),
                    stderr: String::new(),
                })
            }
        }
        let ips = get_current_dns_servers(&Mock);
        assert_eq!(ips, vec!["1.1.1.1".to_string(), "1.0.0.1".to_string()]);
    }

    #[test]
    fn reset_dns_to_dhcp_invokes_reset_server_addresses() {
        use std::sync::Mutex;
        struct Capture(Mutex<Vec<String>>);
        impl CommandRunner for Capture {
            fn run(&self, program: &str, args: &[String]) -> Result<CommandOutput, ElevationError> {
                self.0
                    .lock()
                    .unwrap()
                    .push(format!("{program} {}", args.join(" ")));
                Ok(CommandOutput {
                    exit_code: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
        }
        let runner = Capture(Mutex::new(Vec::new()));
        let msg = reset_dns_to_dhcp(&runner, Language::Id).unwrap();
        assert!(msg.contains("DHCP"));
        let calls = runner.0.lock().unwrap();
        assert!(calls[0].contains("-ResetServerAddresses"));
    }
}
