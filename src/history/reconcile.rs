use serde::{Deserialize, Serialize};

use crate::db::{Database, DbError};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReconcileReport {
    pub sessions_checked: usize,
    pub actions_marked_unverified: usize,
    pub sessions_waiting_reboot: usize,
}

/// Reconciles interrupted sessions/actions after an unexpected crash, forced close, or reboot.
/// Never auto-re-executes unverified actions.
pub fn reconcile_interrupted_sessions(db: &Database) -> Result<ReconcileReport, DbError> {
    let sessions = db.list_sessions()?;
    let mut report = ReconcileReport::default();

    for session in sessions {
        let actions = db.list_actions_for_session(session.id)?;
        let needs_check = session.status == "running"
            || session.status == "in_progress"
            || actions
                .iter()
                .any(|a| a.status == "running" || a.status == "in_progress");

        if !needs_check {
            if session.status == "waiting_reboot" {
                report.sessions_waiting_reboot += 1;
            }
            continue;
        }

        report.sessions_checked += 1;
        let mut has_unverified = false;
        let mut has_succeeded = false;
        let mut has_failed = false;
        let mut has_waiting_reboot = false;

        for action in &actions {
            match action.status.as_str() {
                "running" | "in_progress" => {
                    db.update_action_status(action.id, "unverified", None)?;
                    db.append_event(
                        action.id,
                        "warn",
                        "Tindakan terhenti sebelum selesai (penutupan paksa atau reboot). Status ditandai 'unverified' dan tidak dijalankan ulang otomatis.",
                    )?;
                    report.actions_marked_unverified += 1;
                    has_unverified = true;
                }
                "unverified" => has_unverified = true,
                "succeeded" | "rolled_back" => has_succeeded = true,
                "failed" => has_failed = true,
                "waiting_reboot" => has_waiting_reboot = true,
                _ => {}
            }
        }

        let new_session_status = if has_waiting_reboot && !has_unverified && !has_failed {
            report.sessions_waiting_reboot += 1;
            "waiting_reboot"
        } else if has_unverified && (has_succeeded || has_failed || has_waiting_reboot) {
            "partial"
        } else if has_unverified {
            "unverified"
        } else if has_failed && has_succeeded {
            "partial"
        } else if has_failed {
            "failed"
        } else if has_succeeded {
            "succeeded"
        } else {
            "unverified"
        };

        db.update_session_status(session.id, new_session_status)?;
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconciles_forced_close_partial_and_waiting_reboot_without_reexecution() {
        let db = Database::open_in_memory().unwrap();

        // Session 1: forced close mid-action
        let s1 = db.create_session("repair", "running", "{}").unwrap();
        let a1_ok = db
            .insert_action(s1, "repair.sfc", "succeeded", "{}")
            .unwrap();
        let a1_stuck = db
            .insert_action(s1, "repair.dism", "running", "{}")
            .unwrap();

        // Session 2: waiting reboot
        let s2 = db.create_session("repair", "running", "{}").unwrap();
        let a2_rb = db
            .insert_action(s2, "repair.network", "waiting_reboot", "{}")
            .unwrap();

        // Session 3: pure crash before any action finished
        let s3 = db.create_session("lightener", "running", "{}").unwrap();
        let a3_stuck = db
            .insert_action(s3, "lightener.startup", "in_progress", "{}")
            .unwrap();

        let report = reconcile_interrupted_sessions(&db).unwrap();
        assert_eq!(report.sessions_checked, 3);
        assert_eq!(report.actions_marked_unverified, 2);
        assert_eq!(report.sessions_waiting_reboot, 1);

        assert_eq!(db.get_action(a1_ok).unwrap().unwrap().status, "succeeded");
        assert_eq!(
            db.get_action(a1_stuck).unwrap().unwrap().status,
            "unverified"
        );
        assert_eq!(
            db.get_action(a2_rb).unwrap().unwrap().status,
            "waiting_reboot"
        );
        assert_eq!(
            db.get_action(a3_stuck).unwrap().unwrap().status,
            "unverified"
        );

        let sessions = db.list_sessions().unwrap();
        let s1_rec = sessions.iter().find(|s| s.id == s1).unwrap();
        let s2_rec = sessions.iter().find(|s| s.id == s2).unwrap();
        let s3_rec = sessions.iter().find(|s| s.id == s3).unwrap();
        assert_eq!(s1_rec.status, "partial");
        assert_eq!(s2_rec.status, "waiting_reboot");
        assert_eq!(s3_rec.status, "unverified");
    }
}
