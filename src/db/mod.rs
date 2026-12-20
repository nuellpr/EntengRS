use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const INITIAL_MIGRATION: &str = include_str!("../../migrations/001_initial.sql");

#[derive(Debug, Error)]
pub enum DbError {
    #[error("kesalahan SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("kunci mutex database teracuni")]
    Poisoned,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionRecord {
    pub id: i64,
    pub kind: String,
    pub status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub summary_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActionRecord {
    pub id: i64,
    pub session_id: i64,
    pub action_key: String,
    pub status: String,
    pub preview_json: String,
    pub result_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActionEventRecord {
    pub id: i64,
    pub action_id: i64,
    pub created_at: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupRecord {
    pub id: i64,
    pub action_id: i64,
    pub kind: String,
    pub locator: String,
    pub status: String,
}

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )?;
        conn.execute_batch(INITIAL_MIGRATION)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        conn.execute_batch(INITIAL_MIGRATION)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn create_session(
        &self,
        kind: &str,
        status: &str,
        summary_json: &str,
    ) -> Result<i64, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO sessions (kind, status, started_at, finished_at, summary_json) VALUES (?1, ?2, ?3, NULL, ?4)",
            params![kind, status, now, summary_json],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn finish_session(
        &self,
        session_id: i64,
        status: &str,
        summary_json: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE sessions SET status = ?1, finished_at = ?2, summary_json = ?3 WHERE id = ?4",
            params![status, now, summary_json, session_id],
        )?;
        Ok(())
    }

    pub fn update_session_status(&self, session_id: i64, status: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        conn.execute(
            "UPDATE sessions SET status = ?1 WHERE id = ?2",
            params![status, session_id],
        )?;
        Ok(())
    }

    pub fn insert_action(
        &self,
        session_id: i64,
        action_key: &str,
        status: &str,
        preview_json: &str,
    ) -> Result<i64, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        conn.execute(
            "INSERT INTO actions (session_id, action_key, status, preview_json, result_json) VALUES (?1, ?2, ?3, ?4, NULL)",
            params![session_id, action_key, status, preview_json],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_action_status(
        &self,
        action_id: i64,
        status: &str,
        result_json: Option<&str>,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        conn.execute(
            "UPDATE actions SET status = ?1, result_json = COALESCE(?2, result_json) WHERE id = ?3",
            params![status, result_json, action_id],
        )?;
        Ok(())
    }

    pub fn append_event(&self, action_id: i64, level: &str, message: &str) -> Result<i64, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        let now = Utc::now().to_rfc3339();
        let sanitized = sanitize_log_message(message);
        conn.execute(
            "INSERT INTO action_events (action_id, created_at, level, message) VALUES (?1, ?2, ?3, ?4)",
            params![action_id, now, level, sanitized],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn insert_backup(
        &self,
        action_id: i64,
        kind: &str,
        locator: &str,
        status: &str,
    ) -> Result<i64, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        conn.execute(
            "INSERT INTO backups (action_id, kind, locator, status) VALUES (?1, ?2, ?3, ?4)",
            params![action_id, kind, locator, status],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_backup_status(&self, backup_id: i64, status: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        conn.execute(
            "UPDATE backups SET status = ?1 WHERE id = ?2",
            params![status, backup_id],
        )?;
        Ok(())
    }

    /// Executes an atomic transaction inserting an action and its initial event.
    pub fn record_action_start_tx(
        &self,
        session_id: i64,
        action_key: &str,
        preview_json: &str,
        initial_message: &str,
    ) -> Result<i64, DbError> {
        let mut conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO actions (session_id, action_key, status, preview_json, result_json) VALUES (?1, ?2, 'running', ?3, NULL)",
            params![session_id, action_key, preview_json],
        )?;
        let action_id = tx.last_insert_rowid();
        let now = Utc::now().to_rfc3339();
        let sanitized = sanitize_log_message(initial_message);
        tx.execute(
            "INSERT INTO action_events (action_id, created_at, level, message) VALUES (?1, ?2, 'info', ?3)",
            params![action_id, now, sanitized],
        )?;
        tx.commit()?;
        Ok(action_id)
    }

    pub fn list_sessions(&self) -> Result<Vec<SessionRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, kind, status, started_at, finished_at, summary_json FROM sessions ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SessionRecord {
                id: row.get(0)?,
                kind: row.get(1)?,
                status: row.get(2)?,
                started_at: row.get(3)?,
                finished_at: row.get(4)?,
                summary_json: row.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn list_actions_for_session(&self, session_id: i64) -> Result<Vec<ActionRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, session_id, action_key, status, preview_json, result_json FROM actions WHERE session_id = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([session_id], |row| {
            Ok(ActionRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                action_key: row.get(2)?,
                status: row.get(3)?,
                preview_json: row.get(4)?,
                result_json: row.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn get_action(&self, action_id: i64) -> Result<Option<ActionRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, session_id, action_key, status, preview_json, result_json FROM actions WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([action_id], |row| {
            Ok(ActionRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                action_key: row.get(2)?,
                status: row.get(3)?,
                preview_json: row.get(4)?,
                result_json: row.get(5)?,
            })
        })?;
        if let Some(row) = rows.next() {
            Ok(Some(row?))
        } else {
            Ok(None)
        }
    }

    pub fn list_events_for_action(
        &self,
        action_id: i64,
    ) -> Result<Vec<ActionEventRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, action_id, created_at, level, message FROM action_events WHERE action_id = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([action_id], |row| {
            Ok(ActionEventRecord {
                id: row.get(0)?,
                action_id: row.get(1)?,
                created_at: row.get(2)?,
                level: row.get(3)?,
                message: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn list_backups_for_action(&self, action_id: i64) -> Result<Vec<BackupRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::Poisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, action_id, kind, locator, status FROM backups WHERE action_id = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([action_id], |row| {
            Ok(BackupRecord {
                id: row.get(0)?,
                action_id: row.get(1)?,
                kind: row.get(2)?,
                locator: row.get(3)?,
                status: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }
}

/// Filters sensitive tokens/secrets from system tool output before persisting to SQLite.
pub fn sanitize_log_message(input: &str) -> String {
    let mut out = input.to_string();
    for marker in ["Bearer ", "password=", "token=", "secret=", "api_key="] {
        let needle = marker.to_ascii_lowercase();
        let mut search_from = 0usize;
        while search_from < out.len() {
            let lower_tail = out[search_from..].to_ascii_lowercase();
            let Some(rel) = lower_tail.find(needle.as_str()) else {
                break;
            };
            let value_start = search_from + rel + marker.len();
            let value_end = out[value_start..]
                .find(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '&'))
                .map(|n| value_start + n)
                .unwrap_or(out.len());
            if value_end > value_start {
                out.replace_range(value_start..value_end, "[REDACTED]");
            }
            search_from = value_start + "[REDACTED]".len();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_and_transactional_recording_work() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = Database::open(&dir.path().join("test.db")).expect("open db");

        let sid = db
            .create_session("repair", "running", "{}")
            .expect("create session");
        let aid = db
            .record_action_start_tx(sid, "repair.sfc", "{}", "Memulai SFC")
            .expect("record action");
        let bid = db
            .insert_backup(aid, "restore_point", "RP-101", "verified")
            .expect("insert backup");
        assert!(bid > 0);

        db.update_action_status(aid, "succeeded", Some(r#"{"code":0}"#))
            .expect("update action");
        db.finish_session(sid, "succeeded", r#"{"ok":true}"#)
            .expect("finish session");

        let sessions = db.list_sessions().expect("list sessions");
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].status, "succeeded");
        assert_eq!(db.list_actions_for_session(sid).unwrap().len(), 1);
        assert_eq!(db.list_events_for_action(aid).unwrap().len(), 1);
        assert_eq!(db.list_backups_for_action(aid).unwrap().len(), 1);
    }

    #[test]
    fn foreign_key_violation_is_rejected() {
        let db = Database::open_in_memory().expect("in-memory db");
        let res = db.insert_action(99999, "repair.sfc", "pending", "{}");
        assert!(res.is_err());
    }

    #[test]
    fn log_sanitization_redacts_sensitive_tokens() {
        let raw = "Authorization: Bearer super_secret_123";
        let sanitized = sanitize_log_message(raw);
        assert!(!sanitized.contains("super_secret_123"));
        assert!(sanitized.contains("[REDACTED]"));
    }

    #[test]
    fn log_sanitization_keeps_surrounding_text_and_redacts_all_occurrences() {
        let raw = "login password=hunter2 user=budi token=abc123; status=ok";
        let sanitized = sanitize_log_message(raw);
        assert!(!sanitized.contains("hunter2"));
        assert!(!sanitized.contains("abc123"));
        assert!(sanitized.contains("user=budi"));
        assert!(sanitized.contains("status=ok"));
        assert_eq!(sanitized.matches("[REDACTED]").count(), 2);
    }
}
