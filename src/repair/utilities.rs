use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::windows::{CommandRunner, ElevationError};

#[derive(Debug, Error)]
pub enum UtilitiesError {
    #[error("GUID power plan tidak valid: {0}")]
    InvalidGuid(String),
    #[error("kesalahan eksekusi utilitas: {0}")]
    Command(#[from] ElevationError),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PowerPlanInfo {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RestorePointEntry {
    pub sequence_number: u64,
    pub description: String,
    pub creation_time: String,
}

pub fn parse_powercfg_list(stdout: &str) -> Vec<PowerPlanInfo> {
    let mut plans = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        let Some(guid_pos) = trimmed.find("GUID:") else {
            continue;
        };
        let after = trimmed[guid_pos + 5..].trim();
        let mut parts = after.splitn(2, ' ');
        let Some(guid) = parts.next() else {
            continue;
        };
        if !is_valid_guid(guid) {
            continue;
        }
        let rest = parts.next().unwrap_or("");
        let active = rest.trim_end().ends_with('*');
        let name = rest
            .split('(')
            .nth(1)
            .and_then(|s| s.split(')').next())
            .unwrap_or(guid)
            .trim()
            .to_string();
        plans.push(PowerPlanInfo {
            guid: guid.to_string(),
            name,
            active,
        });
    }
    plans
}

pub fn is_valid_guid(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (idx, b) in bytes.iter().enumerate() {
        if matches!(idx, 8 | 13 | 18 | 23) {
            if *b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

pub fn list_power_plans(runner: &dyn CommandRunner) -> Vec<PowerPlanInfo> {
    match runner.run("powercfg.exe", &["/list".to_string()]) {
        Ok(out) if out.exit_code == 0 => parse_powercfg_list(&out.stdout),
        _ => Vec::new(),
    }
}

pub fn set_power_plan(runner: &dyn CommandRunner, guid: &str) -> Result<(), UtilitiesError> {
    let trimmed = guid.trim();
    if !is_valid_guid(trimmed) {
        return Err(UtilitiesError::InvalidGuid(trimmed.to_string()));
    }
    let out = runner.run(
        "powercfg.exe",
        &["/setactive".to_string(), trimmed.to_string()],
    )?;
    if out.exit_code == 0 {
        Ok(())
    } else {
        Err(UtilitiesError::Command(ElevationError::ExecutionFailed(
            out.stderr,
        )))
    }
}

pub fn list_system_restore_points(runner: &dyn CommandRunner) -> Vec<RestorePointEntry> {
    let Ok(out) = runner.run(
        "powershell.exe",
        &[
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-Command".to_string(),
            "Get-ComputerRestorePoint | Select-Object SequenceNumber,Description,@{N='CreationTime';E={$_.ConvertToDateTime($_.CreationTime).ToString('o')}} | ConvertTo-Json -Compress".to_string(),
        ],
    ) else {
        return Vec::new();
    };
    if out.exit_code != 0 {
        return Vec::new();
    }
    parse_restore_points_json(&out.stdout)
}

#[derive(Deserialize)]
struct RawRp {
    #[serde(rename = "SequenceNumber", default)]
    sequence_number: u64,
    #[serde(rename = "Description", default)]
    description: String,
    #[serde(rename = "CreationTime", default)]
    creation_time: String,
}

pub fn parse_restore_points_json(raw: &str) -> Vec<RestorePointEntry> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<RawRp>>(trimmed)
            .unwrap_or_default()
            .into_iter()
            .map(|r| RestorePointEntry {
                sequence_number: r.sequence_number,
                description: r.description,
                creation_time: r.creation_time,
            })
            .collect()
    } else if let Ok(r) = serde_json::from_str::<RawRp>(trimmed) {
        vec![RestorePointEntry {
            sequence_number: r.sequence_number,
            description: r.description,
            creation_time: r.creation_time,
        }]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows::CommandOutput;

    #[test]
    fn parses_powercfg_list_and_validates_guid() {
        let sample = "Existing Power Schemes (* Active)\r\n-----------------------------------\r\nPower Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *\r\nPower Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)\r\n";
        let plans = parse_powercfg_list(sample);
        assert_eq!(plans.len(), 2);
        assert!(plans[0].active);
        assert_eq!(plans[0].name, "Balanced");
        assert!(!plans[1].active);
        assert_eq!(plans[1].name, "High performance");

        struct RejectingRunner;
        impl CommandRunner for RejectingRunner {
            fn run(&self, _: &str, _: &[String]) -> Result<CommandOutput, ElevationError> {
                Ok(CommandOutput {
                    exit_code: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
        }
        assert!(set_power_plan(&RejectingRunner, "invalid;whoami").is_err());
        assert!(set_power_plan(&RejectingRunner, "381b4222-f694-41f0-9685-ff5bb260df2e").is_ok());
    }
}
