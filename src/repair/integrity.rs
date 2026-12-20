use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::actions::BackupKind;
use crate::db::{Database, DbError};
use crate::i18n::{tr, tr_args};
use crate::recovery::{BackupError, BackupManager, BackupSpec};
use crate::ui::preferences::Language;
use crate::windows::{CommandRunner, ElevationError, ParameterValidator, ValidatedActionRequest};

#[derive(Debug, Error)]
pub enum RepairError {
    #[error("kesalahan validasi/elevasi: {0}")]
    Elevation(#[from] ElevationError),
    #[error("cadangan wajib gagal: {0}")]
    Backup(#[from] BackupError),
    #[error("kesalahan database: {0}")]
    Db(#[from] DbError),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum IntegrityTool {
    Sfc,
    Dism,
    ChkdskReadOnly,
}

impl IntegrityTool {
    pub fn action_key(self) -> &'static str {
        match self {
            IntegrityTool::Sfc => "repair.sfc",
            IntegrityTool::Dism => "repair.dism",
            IntegrityTool::ChkdskReadOnly => "repair.chkdsk_readonly",
        }
    }

    pub fn request(self, drive_letter: Option<&str>) -> ValidatedActionRequest {
        match self {
            IntegrityTool::Sfc => ValidatedActionRequest {
                action_key: self.action_key().to_string(),
                executable: "sfc.exe".to_string(),
                args: vec!["/scannow".to_string()],
            },
            IntegrityTool::Dism => ValidatedActionRequest {
                action_key: self.action_key().to_string(),
                executable: "DISM.exe".to_string(),
                args: vec![
                    "/Online".to_string(),
                    "/Cleanup-Image".to_string(),
                    "/RestoreHealth".to_string(),
                ],
            },
            IntegrityTool::ChkdskReadOnly => {
                let target = drive_letter.unwrap_or("C:");
                ValidatedActionRequest {
                    action_key: self.action_key().to_string(),
                    executable: "chkdsk.exe".to_string(),
                    args: vec![target.to_string()],
                }
            }
        }
    }

    pub fn required_backups(self) -> Vec<BackupKind> {
        match self {
            IntegrityTool::Sfc | IntegrityTool::Dism => vec![BackupKind::RestorePoint],
            IntegrityTool::ChkdskReadOnly => vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum RepairProgress {
    Percentage { percent: f32, message: String },
    Activity { message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepairSummary {
    pub action_id: i64,
    pub action_key: String,
    pub exit_code: i32,
    pub succeeded: bool,
    pub progress_events: Vec<RepairProgress>,
    pub summary: String,
    pub next_steps: Vec<String>,
}

/// Parses a line of stdout from SFC, DISM, or CHKDSK into either percentage progress or indeterminate activity.
pub fn parse_progress_line(line: &str) -> RepairProgress {
    let trimmed = line.trim();
    if let Some(pct) = extract_percentage(trimmed) {
        RepairProgress::Percentage {
            percent: pct,
            message: trimmed.to_string(),
        }
    } else {
        RepairProgress::Activity {
            message: trimmed.to_string(),
        }
    }
}

fn extract_percentage(s: &str) -> Option<f32> {
    let pct_idx = s.find('%')?;
    let before = &s[..pct_idx];
    let num_str: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if num_str.is_empty() {
        return None;
    }
    let val = num_str.parse::<f32>().ok()?;
    if (0.0..=100.0).contains(&val) {
        Some(val)
    } else {
        None
    }
}

/// Shared execution context for running an integrity tool within a repair session.
pub struct IntegrityContext<'a> {
    pub db: &'a Database,
    pub backup_mgr: &'a BackupManager,
    pub runner: &'a dyn CommandRunner,
    pub session_id: i64,
    pub lang: Language,
}

impl IntegrityContext<'_> {
    /// Runs the tool and buffers progress lines into the returned summary.
    pub fn run(
        &self,
        tool: IntegrityTool,
        drive_letter: Option<&str>,
        preview_json: &str,
    ) -> Result<RepairSummary, RepairError> {
        self.run_streaming(tool, drive_letter, preview_json, &mut |_| {})
    }

    /// Runs the tool, forwarding each parsed stdout progress line to `on_progress` as soon
    /// as the tool prints it, enabling real-time UI progress.
    pub fn run_streaming(
        &self,
        tool: IntegrityTool,
        drive_letter: Option<&str>,
        preview_json: &str,
        on_progress: &mut dyn FnMut(&RepairProgress),
    ) -> Result<RepairSummary, RepairError> {
        let req = tool.request(drive_letter);
        ParameterValidator::validate(&req)?;

        let action_id = self.db.record_action_start_tx(
            self.session_id,
            &req.action_key,
            preview_json,
            &tr_args(self.lang, "msg.prep_integrity", &[("key", &req.action_key)]),
        )?;

        let required = tool.required_backups();
        if !required.is_empty() {
            if let Err(err) = self.backup_mgr.ensure_mandatory_backups(
                self.db,
                action_id,
                &required,
                &BackupSpec {
                    action_key: &req.action_key,
                    target: "Windows System Integrity",
                    payload: "{}",
                    expected_post_state: None,
                },
            ) {
                self.db.update_action_status(action_id, "failed", None)?;
                self.db.append_event(action_id, "error", &err.to_string())?;
                return Err(RepairError::Backup(err));
            }
        }

        let mut progress_events = Vec::new();
        let stream_result =
            self.runner
                .run_streaming(&req.executable, &req.args, &mut |line, is_stderr| {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        return;
                    }
                    if is_stderr {
                        let _ = self.db.append_event(action_id, "warn", trimmed);
                        return;
                    }
                    let prog = parse_progress_line(trimmed);
                    let _ = self.db.append_event(action_id, "info", trimmed);
                    on_progress(&prog);
                    progress_events.push(prog);
                });

        let output = match stream_result {
            Ok(output) => output,
            Err(err) => {
                let error_json = serde_json::json!({ "error": err.to_string() }).to_string();
                let _ = self
                    .db
                    .update_action_status(action_id, "failed", Some(&error_json));
                let _ = self.db.append_event(action_id, "error", &err.to_string());
                return Err(RepairError::Elevation(err));
            }
        };

        let succeeded = output.exit_code == 0;
        let (summary, next_steps) =
            translate_result(tool, output.exit_code, &output.stdout, self.lang);
        let status = if succeeded { "succeeded" } else { "failed" };

        let result_json = serde_json::json!({
            "exit_code": output.exit_code,
            "summary": summary,
            "next_steps": next_steps,
        })
        .to_string();

        self.db
            .update_action_status(action_id, status, Some(&result_json))?;

        Ok(RepairSummary {
            action_id,
            action_key: req.action_key,
            exit_code: output.exit_code,
            succeeded,
            progress_events,
            summary,
            next_steps,
        })
    }
}

/// SFC output is localized by Windows, so check both English and Indonesian phrasing.
fn sfc_found_no_violations(lower: &str) -> bool {
    lower.contains("did not find any integrity violations")
        || lower.contains("no integrity violations")
        || lower.contains("tidak menemukan pelanggaran integritas")
}

fn translate_result(
    tool: IntegrityTool,
    exit_code: i32,
    stdout: &str,
    lang: Language,
) -> (String, Vec<String>) {
    let lower = stdout.to_ascii_lowercase();
    match (tool, exit_code) {
        (IntegrityTool::Sfc, 0) => {
            if sfc_found_no_violations(&lower) {
                (
                    tr(lang, "int.sfc_clean"),
                    vec![tr(lang, "int.sfc_clean_next")],
                )
            } else {
                (
                    tr(lang, "int.sfc_repaired"),
                    vec![tr(lang, "int.sfc_repaired_next")],
                )
            }
        }
        (IntegrityTool::Dism, 0) => (tr(lang, "int.dism_ok"), vec![tr(lang, "int.dism_next")]),
        (IntegrityTool::ChkdskReadOnly, 0) => {
            (tr(lang, "int.chkdsk_ok"), vec![tr(lang, "int.chkdsk_next")])
        }
        (_, code) => (
            tr_args(lang, "int.exit_code", &[("code", &code.to_string())]),
            vec![tr(lang, "int.exit_next1"), tr(lang, "int.exit_next2")],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::RestorePointProvider;
    use crate::windows::CommandOutput;

    struct OkRp;
    impl RestorePointProvider for OkRp {
        fn create_restore_point(&self, _: &str) -> Result<String, String> {
            Ok("RP-INT-1".to_string())
        }
    }

    struct MockRunner {
        output: CommandOutput,
    }

    impl CommandRunner for MockRunner {
        fn run(&self, _exe: &str, _args: &[String]) -> Result<CommandOutput, ElevationError> {
            Ok(self.output.clone())
        }
    }

    #[test]
    fn parses_percentage_and_indeterminate_progress() {
        assert!(matches!(
            parse_progress_line("Verification 45% complete."),
            RepairProgress::Percentage { percent, .. } if (percent - 45.0).abs() < 0.01
        ));
        assert!(matches!(
            parse_progress_line("[========== 100.0% ==========]"),
            RepairProgress::Percentage { percent, .. } if (percent - 100.0).abs() < 0.01
        ));
        assert!(matches!(
            parse_progress_line("Beginning system scan. This process will take some time."),
            RepairProgress::Activity { .. }
        ));
    }

    #[test]
    fn integrity_repair_runs_and_persists_events_and_summary() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let sid = db.create_session("repair", "running", "{}").unwrap();

        let runner = MockRunner {
            output: CommandOutput {
                exit_code: 0,
                stdout: "Beginning system scan.\nVerification 50% complete.\nWindows Resource Protection did not find any integrity violations.\n".to_string(),
                stderr: String::new(),
            },
        };

        let ctx = IntegrityContext {
            db: &db,
            backup_mgr: &backup_mgr,
            runner: &runner,
            session_id: sid,
            lang: Language::Id,
        };
        let summary = ctx.run(IntegrityTool::Sfc, None, "{}").unwrap();

        assert!(summary.succeeded);
        assert_eq!(summary.progress_events.len(), 3);
        assert_eq!(
            db.list_events_for_action(summary.action_id).unwrap().len(),
            4
        );
        assert_eq!(
            db.get_action(summary.action_id).unwrap().unwrap().status,
            "succeeded"
        );
    }

    #[test]
    fn sfc_indonesian_clean_output_is_not_reported_as_repaired() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let sid = db.create_session("repair", "running", "{}").unwrap();

        let runner = MockRunner {
            output: CommandOutput {
                exit_code: 0,
                stdout: "Memulai pemeriksaan sistem.\nWindows Resource Protection tidak menemukan pelanggaran integritas.\n".to_string(),
                stderr: String::new(),
            },
        };

        let ctx = IntegrityContext {
            db: &db,
            backup_mgr: &backup_mgr,
            runner: &runner,
            session_id: sid,
            lang: Language::Id,
        };
        let summary = ctx.run(IntegrityTool::Sfc, None, "{}").unwrap();

        assert_eq!(
            summary.summary,
            crate::i18n::tr(Language::Id, "int.sfc_clean")
        );
    }

    #[test]
    fn streaming_runner_forwards_progress_lines_to_callback() {
        struct StreamingRunner;
        impl CommandRunner for StreamingRunner {
            fn run(&self, _: &str, _: &[String]) -> Result<CommandOutput, ElevationError> {
                unreachable!("jalur streaming harus dipakai");
            }
            fn run_streaming(
                &self,
                _: &str,
                _: &[String],
                on_line: &mut dyn FnMut(&str, bool),
            ) -> Result<CommandOutput, ElevationError> {
                on_line("Verification 25% complete.", false);
                on_line("Verification 100% complete.", false);
                on_line("peringatan stderr", true);
                Ok(CommandOutput {
                    exit_code: 0,
                    stdout: "Verification 25% complete.\nVerification 100% complete.\n".to_string(),
                    stderr: "peringatan stderr\n".to_string(),
                })
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let backup_mgr = BackupManager::new(dir.path().to_path_buf(), Box::new(OkRp));
        let sid = db.create_session("repair", "running", "{}").unwrap();

        let ctx = IntegrityContext {
            db: &db,
            backup_mgr: &backup_mgr,
            runner: &StreamingRunner,
            session_id: sid,
            lang: Language::Id,
        };
        let mut seen = Vec::new();
        let summary = ctx
            .run_streaming(IntegrityTool::Sfc, None, "{}", &mut |progress| {
                seen.push(progress.clone())
            })
            .unwrap();

        assert_eq!(seen.len(), 2);
        assert!(matches!(
            &seen[0],
            RepairProgress::Percentage { percent, .. } if (percent - 25.0).abs() < 0.01
        ));
        assert_eq!(summary.progress_events.len(), 2);
        // 1 initial event + 2 stdout lines + 1 stderr warning
        assert_eq!(
            db.list_events_for_action(summary.action_id).unwrap().len(),
            4
        );
    }
}
