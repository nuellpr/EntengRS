use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::actions::BackupKind;
use crate::db::{Database, DbError};
use crate::i18n::tr;
use crate::recovery::{BackupError, BackupManager, BackupSpec};
use crate::ui::preferences::Language;
use crate::windows::{CommandRunner, ElevationError, ParameterValidator, ValidatedActionRequest};

#[derive(Debug, Error)]
pub enum NetworkRepairError {
    #[error("kesalahan validasi/perintah jaringan: {0}")]
    Command(#[from] ElevationError),
    #[error("kesalahan cadangan: {0}")]
    Backup(#[from] BackupError),
    #[error("kesalahan database: {0}")]
    Db(#[from] DbError),
    #[error("kesalahan serialisasi: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NetworkRepairResult {
    pub action_id: i64,
    pub dns_flushed: bool,
    pub winsock_reset: bool,
    pub tcpip_reset: bool,
    pub connected_before: bool,
    pub connected_after: bool,
    pub reboot_required: bool,
    pub summary: String,
}

pub trait ConnectivityProbe: Send + Sync {
    fn is_connected(&self) -> bool;
}

#[derive(Debug, Default, Clone)]
pub struct SystemConnectivityProbe;

impl ConnectivityProbe for SystemConnectivityProbe {
    fn is_connected(&self) -> bool {
        std::net::TcpStream::connect_timeout(
            &"1.1.1.1:53".parse().expect("valid socket addr"),
            std::time::Duration::from_secs(2),
        )
        .is_ok()
    }
}

pub fn repair_network(
    db: &Database,
    backup_mgr: &BackupManager,
    runner: &dyn CommandRunner,
    probe: &dyn ConnectivityProbe,
    session_id: i64,
    lang: Language,
) -> Result<NetworkRepairResult, NetworkRepairError> {
    let connected_before = probe.is_connected();

    let action_id = db.record_action_start_tx(
        session_id,
        "repair.network",
        "{}",
        "Memulai perbaikan jaringan (DNS, Winsock, TCP/IP)",
    )?;

    let outcome: Result<NetworkRepairResult, NetworkRepairError> = (|| {
        let snapshot_out = runner.run("ipconfig.exe", &["/all".to_string()])?;
        backup_mgr.ensure_mandatory_backups(
            db,
            action_id,
            &[BackupKind::Config],
            &BackupSpec {
                action_key: "repair.network",
                target: "Windows Network Stack",
                payload: &snapshot_out.stdout,
                expected_post_state: None,
            },
        )?;

        let steps = [
            ("ipconfig.exe", vec!["/flushdns".to_string()]),
            (
                "netsh.exe",
                vec!["winsock".to_string(), "reset".to_string()],
            ),
            (
                "netsh.exe",
                vec!["int".to_string(), "ip".to_string(), "reset".to_string()],
            ),
        ];

        let mut outcomes = [false; 3];
        for (idx, (exe, args)) in steps.iter().enumerate() {
            let req = ValidatedActionRequest {
                action_key: "repair.network".to_string(),
                executable: (*exe).to_string(),
                args: args.clone(),
            };
            ParameterValidator::validate(&req)?;
            let out = runner.run(exe, args)?;
            outcomes[idx] = out.exit_code == 0;
            db.append_event(
                action_id,
                if outcomes[idx] { "info" } else { "warn" },
                &format!("{exe} {} -> kode {}", args.join(" "), out.exit_code),
            )?;
        }

        let all_steps_ok = outcomes.iter().all(|ok| *ok);
        let reboot_required = outcomes[1] || outcomes[2];
        let status = if reboot_required {
            "waiting_reboot"
        } else if all_steps_ok {
            "succeeded"
        } else {
            "failed"
        };

        let summary = if reboot_required {
            tr(lang, "net.summary_reboot")
        } else if all_steps_ok {
            tr(lang, "net.summary_ok")
        } else {
            tr(lang, "net.summary_failed")
        };

        let res = NetworkRepairResult {
            action_id,
            dns_flushed: outcomes[0],
            winsock_reset: outcomes[1],
            tcpip_reset: outcomes[2],
            connected_before,
            connected_after: probe.is_connected(),
            reboot_required,
            summary,
        };

        db.update_action_status(action_id, status, Some(&serde_json::to_string(&res)?))?;
        Ok(res)
    })();

    match outcome {
        Ok(res) => Ok(res),
        Err(err) => {
            let error_json = serde_json::json!({ "error": err.to_string() }).to_string();
            let _ = db.update_action_status(action_id, "failed", Some(&error_json));
            let _ = db.append_event(action_id, "error", &err.to_string());
            Err(err)
        }
    }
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
            Ok("RP-NET".to_string())
        }
    }

    struct RecordingRunner {
        calls: Mutex<Vec<(String, Vec<String>)>>,
    }

    impl CommandRunner for RecordingRunner {
        fn run(&self, exe: &str, args: &[String]) -> Result<CommandOutput, ElevationError> {
            self.calls
                .lock()
                .unwrap()
                .push((exe.to_string(), args.to_vec()));
            Ok(CommandOutput {
                exit_code: 0,
                stdout: "Successfully reset".to_string(),
                stderr: String::new(),
            })
        }
    }

    struct FixedProbe(bool);
    impl ConnectivityProbe for FixedProbe {
        fn is_connected(&self) -> bool {
            self.0
        }
    }

    #[test]
    fn network_repair_executes_sequence_and_marks_waiting_reboot() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let runner = RecordingRunner {
            calls: Mutex::new(Vec::new()),
        };
        let sid = db.create_session("repair", "running", "{}").unwrap();

        let res = repair_network(
            &db,
            &backup_mgr,
            &runner,
            &FixedProbe(true),
            sid,
            Language::Id,
        )
        .unwrap();
        assert!(res.dns_flushed);
        assert!(res.winsock_reset);
        assert!(res.tcpip_reset);
        assert!(res.reboot_required);
        assert_eq!(
            db.get_action(res.action_id).unwrap().unwrap().status,
            "waiting_reboot"
        );
        assert_eq!(runner.calls.lock().unwrap().len(), 4);
    }
}
