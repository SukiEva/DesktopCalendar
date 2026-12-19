use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use uuid::Uuid;

use crate::domain::{
    validate_todo_fields, AppSettings, CreateSourceInput, CreateTodoInput, DomainError,
    ReminderSettings, Schedule, SourceType, SourceView, Todo, TodoKind, UpdateSourceInput,
    UpdateTodoInput,
};

const MIGRATION_0001: &str = include_str!("../../migrations/0001_init.sql");

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DomainError> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.run_migrations()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, DomainError> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.run_migrations()?;
        Ok(db)
    }

    fn run_migrations(&self) -> Result<(), DomainError> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at INTEGER NOT NULL
            );",
        )?;
        let applied: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if applied.is_none() {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(MIGRATION_0001)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (1, ?1)",
                params![Utc::now().timestamp()],
            )?;
            tx.commit()?;
        }
        // Ensure sort_order exists on existing local dev DBs
        let has_sort_order: bool = conn
            .prepare("PRAGMA table_info(todos)")?
            .query_map([], |r| r.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|name| name == "sort_order");
        if !has_sort_order {
            conn.execute_batch(
                "ALTER TABLE todos ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0;",
            )?;
        }

        // Migration v2: allow `outlook_local` in `sources.source_type` CHECK constraint
        let applied_v2: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = 2",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if applied_v2.is_none() {
            conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
            let migrate_res: Result<(), rusqlite::Error> = (|| {
                let tx = conn.unchecked_transaction()?;
                tx.execute_batch(
                    "CREATE TABLE sources_v2 (
                        id               TEXT PRIMARY KEY,
                        name             TEXT NOT NULL,
                        source_type      TEXT NOT NULL CHECK (source_type IN ('ics', 'http_pull', 'local_push', 'outlook_local')),
                        enabled          INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
                        config_json      TEXT NOT NULL,
                        last_sync_at     INTEGER,
                        last_sync_status TEXT CHECK (last_sync_status IN ('ok', 'error')),
                        last_sync_error  TEXT,
                        created_at       INTEGER NOT NULL,
                        updated_at       INTEGER NOT NULL
                    );
                    INSERT INTO sources_v2 (
                        id, name, source_type, enabled, config_json,
                        last_sync_at, last_sync_status, last_sync_error,
                        created_at, updated_at
                    )
                    SELECT
                        id, name, source_type, enabled, config_json,
                        last_sync_at, last_sync_status, last_sync_error,
                        created_at, updated_at
                    FROM sources;
                    DROP TABLE sources;
                    ALTER TABLE sources_v2 RENAME TO sources;",
                )?;
                tx.execute(
                    "INSERT INTO schema_migrations (version, applied_at) VALUES (2, ?1)",
                    params![Utc::now().timestamp()],
                )?;
                tx.commit()?;
                Ok(())
            })();
            let _ = conn.execute_batch("PRAGMA foreign_keys = ON;");
            migrate_res?;
        }

        // Migration v3: allow `plugin` in `sources.source_type` CHECK constraint
        // and add `plugin_source_state` & `plugin_sync_logs` tables.
        let applied_v3: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = 3",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if applied_v3.is_none() {
            conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
            let migrate_res: Result<(), rusqlite::Error> = (|| {
                let tx = conn.unchecked_transaction()?;
                tx.execute_batch(
                    "CREATE TABLE sources_v3 (
                        id               TEXT PRIMARY KEY,
                        name             TEXT NOT NULL,
                        source_type      TEXT NOT NULL CHECK (source_type IN ('ics', 'http_pull', 'local_push', 'outlook_local', 'plugin')),
                        enabled          INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
                        config_json      TEXT NOT NULL,
                        last_sync_at     INTEGER,
                        last_sync_status TEXT CHECK (last_sync_status IN ('ok', 'error')),
                        last_sync_error  TEXT,
                        created_at       INTEGER NOT NULL,
                        updated_at       INTEGER NOT NULL
                    );
                    INSERT INTO sources_v3 (
                        id, name, source_type, enabled, config_json,
                        last_sync_at, last_sync_status, last_sync_error,
                        created_at, updated_at
                    )
                    SELECT
                        id, name, source_type, enabled, config_json,
                        last_sync_at, last_sync_status, last_sync_error,
                        created_at, updated_at
                    FROM sources;
                    DROP TABLE sources;
                    ALTER TABLE sources_v3 RENAME TO sources;

                    CREATE TABLE IF NOT EXISTS plugin_source_state (
                        source_id  TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
                        state_json TEXT NOT NULL DEFAULT '{}',
                        updated_at INTEGER NOT NULL
                    );

                    CREATE TABLE IF NOT EXISTS plugin_sync_logs (
                        source_id  TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
                        logs_json  TEXT NOT NULL DEFAULT '[]',
                        updated_at INTEGER NOT NULL
                    );",
                )?;
                tx.execute(
                    "INSERT INTO schema_migrations (version, applied_at) VALUES (3, ?1)",
                    params![Utc::now().timestamp()],
                )?;
                tx.commit()?;
                Ok(())
            })();
            let _ = conn.execute_batch("PRAGMA foreign_keys = ON;");
            migrate_res?;
        }
        Ok(())
    }

    pub fn with_conn<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T, DomainError>) -> Result<T, DomainError> {
        let mut conn = self.conn.lock().expect("db mutex poisoned");
        f(&mut conn)
    }

    pub fn list_todos(&self, include_completed: bool) -> Result<Vec<Todo>, DomainError> {
        self.with_conn(|conn| {
            let sql = if include_completed {
                "SELECT id, title, notes, link, kind, important, urgent,
                        schedule_kind, start_date, end_date, start_at, end_at,
                        remind_before_minutes, completed_at, source_id, external_id,
                        sort_order, created_at, updated_at
                 FROM todos
                 ORDER BY CASE WHEN sort_order > 0 THEN 0 ELSE 1 END, sort_order ASC, created_at DESC"
            } else {
                "SELECT id, title, notes, link, kind, important, urgent,
                        schedule_kind, start_date, end_date, start_at, end_at,
                        remind_before_minutes, completed_at, source_id, external_id,
                        sort_order, created_at, updated_at
                 FROM todos
                 WHERE completed_at IS NULL
                 ORDER BY CASE WHEN sort_order > 0 THEN 0 ELSE 1 END, sort_order ASC, created_at DESC"
            };
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map([], map_todo_row)?;
            let mut result = Vec::new();
            for row in rows {
                result.push(row?);
            }
            Ok(result)
        })
    }

    pub fn create_todo(&self, input: CreateTodoInput) -> Result<Todo, DomainError> {
        let settings = self.get_settings()?;
        let remind = match input.remind_before_minutes {
            Some(explicit) => explicit,
            None => default_reminder_for(&settings.reminders, input.kind, &input.schedule),
        };
        let remind = if matches!(input.schedule, Schedule::Timed { .. }) {
            remind
        } else {
            None
        };
        validate_todo_fields(&input.title, &input.link, input.kind, &input.schedule, remind)?;

        let now = Utc::now().timestamp();
        let id = Uuid::now_v7().to_string();
        let (sk, sd, ed, sa, ea) = schedule_to_columns(&input.schedule);

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO todos (
                    id, title, notes, link, kind, important, urgent,
                    schedule_kind, start_date, end_date, start_at, end_at,
                    remind_before_minutes, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    id,
                    input.title.trim(),
                    input.notes,
                    input.link.trim(),
                    input.kind.as_str(),
                    i64::from(input.important),
                    i64::from(input.urgent),
                    sk,
                    sd,
                    ed,
                    sa,
                    ea,
                    remind.map(i64::from),
                    now,
                    now,
                ],
            )?;
            get_todo_by_id(conn, &id)
        })
    }

    pub fn update_todo(&self, input: UpdateTodoInput) -> Result<Todo, DomainError> {
        self.with_conn(|conn| {
            let current = get_todo_by_id(conn, &input.id)?;
            let title = input.title.unwrap_or(current.title);
            let notes = input.notes.unwrap_or(current.notes);
            let link = input.link.unwrap_or(current.link);
            let kind = input.kind.unwrap_or(current.kind);
            let important = input.important.unwrap_or(current.important);
            let urgent = input.urgent.unwrap_or(current.urgent);
            let schedule = input.schedule.unwrap_or(current.schedule);
            let mut remind = match input.remind_before_minutes {
                Some(explicit) => explicit,
                None => current.remind_before_minutes,
            };
            if !matches!(schedule, Schedule::Timed { .. }) {
                remind = None;
            }
            validate_todo_fields(&title, &link, kind, &schedule, remind)?;

            let now = Utc::now().timestamp();
            let (sk, sd, ed, sa, ea) = schedule_to_columns(&schedule);

            conn.execute(
                "UPDATE todos
                 SET title = ?2, notes = ?3, link = ?4, kind = ?5, important = ?6, urgent = ?7,
                     schedule_kind = ?8, start_date = ?9, end_date = ?10,
                     start_at = ?11, end_at = ?12, remind_before_minutes = ?13,
                     updated_at = ?14
                 WHERE id = ?1",
                params![
                    input.id,
                    title.trim(),
                    notes,
                    link.trim(),
                    kind.as_str(),
                    i64::from(important),
                    i64::from(urgent),
                    sk,
                    sd,
                    ed,
                    sa,
                    ea,
                    remind.map(i64::from),
                    now,
                ],
            )?;
            get_todo_by_id(conn, &input.id)
        })
    }

    pub fn toggle_todo_complete(&self, id: &str, completed: bool) -> Result<Todo, DomainError> {
        let now = Utc::now().timestamp();
        let completed_at = if completed { Some(now) } else { None };
        self.with_conn(|conn| {
            let affected = conn.execute(
                "UPDATE todos SET completed_at = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, completed_at, now],
            )?;
            if affected == 0 {
                return Err(DomainError::NotFound(format!("todo {id}")));
            }
            get_todo_by_id(conn, id)
        })
    }

    pub fn delete_todo(&self, id: &str) -> Result<(), DomainError> {
        self.with_conn(|conn| {
            let affected = conn.execute("DELETE FROM todos WHERE id = ?1", params![id])?;
            if affected == 0 {
                return Err(DomainError::NotFound(format!("todo {id}")));
            }
            Ok(())
        })
    }

    pub fn reorder_todos(&self, ordered_ids: &[String]) -> Result<(), DomainError> {
        let now = Utc::now().timestamp();
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            for (idx, id) in ordered_ids.iter().enumerate() {
                tx.execute(
                    "UPDATE todos SET sort_order = ?2, updated_at = ?3 WHERE id = ?1",
                    params![id, (idx as i64) + 1, now],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// One-shot auto-complete for ended meetings (respects manual undo).
    pub fn auto_complete_ended_meetings(&self, now_utc: i64) -> Result<usize, DomainError> {
        self.with_conn(|conn| {
            let count = conn.execute(
                "UPDATE todos
                 SET completed_at = ?1,
                     auto_completed_for_end_at = end_at,
                     updated_at = ?1
                 WHERE kind = 'meeting'
                   AND completed_at IS NULL
                   AND end_at IS NOT NULL
                   AND end_at <= ?1
                   AND (auto_completed_for_end_at IS NULL OR auto_completed_for_end_at != end_at)",
                params![now_utc],
            )?;
            Ok(count)
        })
    }

    /// On startup, silently mark reminders missed more than 60s ago so we never backfill stale notifications.
    pub fn silence_missed_reminders(&self, now_utc: i64) -> Result<usize, DomainError> {
        self.with_conn(|conn| {
            let count = conn.execute(
                "UPDATE todos
                 SET reminded_for_start_at = start_at
                 WHERE schedule_kind = 'timed'
                   AND completed_at IS NULL
                   AND remind_before_minutes IS NOT NULL
                   AND start_at IS NOT NULL
                   AND (start_at - remind_before_minutes * 60) < (?1 - 60)
                   AND (reminded_for_start_at IS NULL OR reminded_for_start_at != start_at)",
                params![now_utc],
            )?;
            Ok(count)
        })
    }

    /// Atomically find and mark reminders due within [now_utc - 60, now_utc].
    pub fn pop_due_reminders(&self, now_utc: i64) -> Result<Vec<Todo>, DomainError> {
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            let mut stmt = tx.prepare(
                "SELECT id, title, notes, link, kind, important, urgent,
                        schedule_kind, start_date, end_date, start_at, end_at,
                        remind_before_minutes, completed_at, source_id, external_id,
                        sort_order, created_at, updated_at
                 FROM todos
                 WHERE schedule_kind = 'timed'
                   AND completed_at IS NULL
                   AND remind_before_minutes IS NOT NULL
                   AND start_at IS NOT NULL
                   AND (start_at - remind_before_minutes * 60) <= ?1
                   AND (start_at - remind_before_minutes * 60) >= (?1 - 60)
                   AND (reminded_for_start_at IS NULL OR reminded_for_start_at != start_at)",
            )?;
            let due: Vec<Todo> = stmt
                .query_map(params![now_utc], map_todo_row)?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            for todo in &due {
                if let Schedule::Timed { start_at, .. } = todo.schedule {
                    tx.execute(
                        "UPDATE todos SET reminded_for_start_at = ?2 WHERE id = ?1",
                        params![todo.id, start_at],
                    )?;
                }
            }
            tx.commit()?;
            Ok(due)
        })
    }

    pub fn get_settings(&self) -> Result<AppSettings, DomainError> {
        self.with_conn(|conn| {
            let mut settings = AppSettings::default();
            if let Some(raw) = get_setting_raw(conn, "window")? {
                settings.window = serde_json::from_str(&raw)?;
            }
            if let Some(raw) = get_setting_raw(conn, "reminders")? {
                settings.reminders = serde_json::from_str(&raw)?;
            }
            if let Some(raw) = get_setting_raw(conn, "general")? {
                settings.general = serde_json::from_str(&raw)?;
            }
            if let Some(raw) = get_setting_raw(conn, "local_push")? {
                settings.local_push = serde_json::from_str(&raw)?;
            }
            if let Some(raw) = get_setting_raw(conn, "proxy")? {
                settings.proxy = serde_json::from_str(&raw)?;
            }
            Ok(settings)
        })
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), DomainError> {
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            put_setting_raw(&tx, "window", &serde_json::to_string(&settings.window)?)?;
            put_setting_raw(&tx, "reminders", &serde_json::to_string(&settings.reminders)?)?;
            put_setting_raw(&tx, "general", &serde_json::to_string(&settings.general)?)?;
            put_setting_raw(&tx, "local_push", &serde_json::to_string(&settings.local_push)?)?;
            put_setting_raw(&tx, "proxy", &serde_json::to_string(&settings.proxy)?)?;
            tx.commit()?;
            Ok(())
        })
    }

    pub fn list_sources(&self) -> Result<Vec<SourceView>, DomainError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, source_type, enabled, config_json,
                        last_sync_at, last_sync_status, last_sync_error
                 FROM sources
                 ORDER BY created_at ASC",
            )?;
            let rows = stmt.query_map([], map_source_row)?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn get_source(&self, id: &str) -> Result<SourceView, DomainError> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, name, source_type, enabled, config_json,
                        last_sync_at, last_sync_status, last_sync_error
                 FROM sources WHERE id = ?1",
                params![id],
                map_source_row,
            )
            .optional()?
            .ok_or_else(|| DomainError::NotFound(format!("source {id}")))
        })
    }

    pub fn create_source(&self, input: CreateSourceInput) -> Result<SourceView, DomainError> {
        if input.name.trim().is_empty() {
            return Err(DomainError::Validation("source name cannot be empty".into()));
        }
        let now = Utc::now().timestamp();
        let id = format!("src_{}", Uuid::now_v7().simple());
        let cfg_str = serde_json::to_string(&input.config_json)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO sources (
                    id, name, source_type, enabled, config_json, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    id,
                    input.name.trim(),
                    input.source_type.as_str(),
                    i64::from(input.enabled),
                    cfg_str,
                    now,
                    now,
                ],
            )?;
            Ok(())
        })?;
        self.get_source(&id)
    }

    pub fn update_source(&self, input: UpdateSourceInput) -> Result<SourceView, DomainError> {
        let current = self.get_source(&input.id)?;
        let name = input.name.unwrap_or(current.name);
        if name.trim().is_empty() {
            return Err(DomainError::Validation("source name cannot be empty".into()));
        }
        let enabled = input.enabled.unwrap_or(current.enabled);
        let config_json = input.config_json.unwrap_or(current.config_json);
        let cfg_str = serde_json::to_string(&config_json)?;
        let now = Utc::now().timestamp();

        self.with_conn(|conn| {
            conn.execute(
                "UPDATE sources
                 SET name = ?2, enabled = ?3, config_json = ?4, updated_at = ?5
                 WHERE id = ?1",
                params![input.id, name.trim(), i64::from(enabled), cfg_str, now],
            )?;
            Ok(())
        })?;
        self.get_source(&input.id)
    }

    pub fn delete_source(&self, id: &str) -> Result<(), DomainError> {
        let now = Utc::now().timestamp();
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            // Delete uncompleted todos from this source; keep completed ones detached
            tx.execute(
                "DELETE FROM todos WHERE source_id = ?1 AND completed_at IS NULL",
                params![id],
            )?;
            tx.execute(
                "UPDATE todos SET source_id = NULL, external_id = NULL, updated_at = ?2 WHERE source_id = ?1",
                params![id, now],
            )?;
            let affected = tx.execute("DELETE FROM sources WHERE id = ?1", params![id])?;
            if affected == 0 {
                return Err(DomainError::NotFound(format!("source {id}")));
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn record_source_sync_status(
        &self,
        id: &str,
        ok: bool,
        error_msg: Option<&str>,
    ) -> Result<(), DomainError> {
        let now = Utc::now().timestamp();
        let status = if ok { "ok" } else { "error" };
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE sources
                 SET last_sync_at = ?2, last_sync_status = ?3, last_sync_error = ?4, updated_at = ?2
                 WHERE id = ?1",
                params![id, now, status, error_msg],
            )?;
            Ok(())
        })
    }

    pub fn delete_external_item(&self, source_id: &str, external_id: &str) -> Result<bool, DomainError> {
        let now = Utc::now().timestamp();
        self.with_conn(|conn| {
            let row: Option<(String, Option<i64>)> = conn
                .query_row(
                    "SELECT id, completed_at FROM todos WHERE source_id = ?1 AND external_id = ?2",
                    params![source_id, external_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            match row {
                None => Ok(false),
                Some((todo_id, None)) => {
                    conn.execute("DELETE FROM todos WHERE id = ?1", params![todo_id])?;
                    Ok(true)
                }
                Some((todo_id, Some(_))) => {
                    conn.execute(
                        "UPDATE todos SET source_id = NULL, external_id = NULL, updated_at = ?2 WHERE id = ?1",
                        params![todo_id, now],
                    )?;
                    Ok(false)
                }
            }
        })
    }
    pub fn get_plugin_source_state(&self, source_id: &str) -> Result<serde_json::Map<String, serde_json::Value>, DomainError> {
        self.with_conn(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT state_json FROM plugin_source_state WHERE source_id = ?1",
                    params![source_id],
                    |r| r.get(0),
                )
                .optional()?;
            match raw {
                Some(s) => match serde_json::from_str::<serde_json::Value>(&s) {
                    Ok(serde_json::Value::Object(map)) => Ok(map),
                    _ => Ok(serde_json::Map::new()),
                },
                None => Ok(serde_json::Map::new()),
            }
        })
    }

    pub fn save_plugin_source_state(
        &self,
        source_id: &str,
        state: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<(), DomainError> {
        let serialized = serde_json::to_string(&serde_json::Value::Object(state.clone()))
            .map_err(|e| DomainError::Validation(format!("invalid plugin state json: {e}")))?;
        if serialized.len() > 64 * 1024 {
            return Err(DomainError::Validation(
                "plugin state exceeds 64 KB limit".into(),
            ));
        }
        let now = Utc::now().timestamp();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO plugin_source_state (source_id, state_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(source_id) DO UPDATE SET state_json = excluded.state_json, updated_at = excluded.updated_at",
                params![source_id, serialized, now],
            )?;
            Ok(())
        })
    }

    pub fn get_plugin_sync_logs(&self, source_id: &str) -> Result<serde_json::Value, DomainError> {
        self.with_conn(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT logs_json FROM plugin_sync_logs WHERE source_id = ?1",
                    params![source_id],
                    |r| r.get(0),
                )
                .optional()?;
            match raw {
                Some(s) => Ok(serde_json::from_str(&s).unwrap_or_else(|_| serde_json::json!([]))),
                None => Ok(serde_json::json!([])),
            }
        })
    }

    pub fn save_plugin_sync_logs(
        &self,
        source_id: &str,
        logs_json: &serde_json::Value,
    ) -> Result<(), DomainError> {
        let serialized = serde_json::to_string(logs_json)
            .map_err(|e| DomainError::Validation(format!("invalid plugin logs json: {e}")))?;
        let now = Utc::now().timestamp();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO plugin_sync_logs (source_id, logs_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(source_id) DO UPDATE SET logs_json = excluded.logs_json, updated_at = excluded.updated_at",
                params![source_id, serialized, now],
            )?;
            Ok(())
        })
    }
}

fn map_source_row(row: &Row<'_>) -> rusqlite::Result<SourceView> {
    let st_str: String = row.get(2)?;
    let source_type = SourceType::from_db(&st_str).unwrap_or(SourceType::HttpPull);
    let raw_cfg: String = row.get(4)?;
    let config_json = serde_json::from_str(&raw_cfg).unwrap_or_else(|_| serde_json::json!({}));
    Ok(SourceView {
        id: row.get(0)?,
        name: row.get(1)?,
        source_type,
        enabled: row.get::<_, i64>(3)? != 0,
        config_json,
        last_sync_at: row.get(5)?,
        last_sync_status: row.get(6)?,
        last_sync_error: row.get(7)?,
    })
}

fn get_setting_raw(conn: &Connection, key: &str) -> Result<Option<String>, DomainError> {
    Ok(conn
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()?)
}

fn put_setting_raw(conn: &Connection, key: &str, value_json: &str) -> Result<(), DomainError> {
    conn.execute(
        "INSERT INTO app_settings (key, value_json) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        params![key, value_json],
    )?;
    Ok(())
}

pub fn default_reminder_for(
    settings: &ReminderSettings,
    kind: TodoKind,
    schedule: &Schedule,
) -> Option<u16> {
    if !matches!(schedule, Schedule::Timed { .. }) {
        return None;
    }
    match kind {
        TodoKind::Meeting => settings.default_meeting_minutes,
        TodoKind::Task => settings.default_task_minutes,
    }
}

pub fn schedule_to_columns(
    schedule: &Schedule,
) -> (&'static str, Option<&str>, Option<&str>, Option<i64>, Option<i64>) {
    match schedule {
        Schedule::None => ("none", None, None, None, None),
        Schedule::AllDay {
            start_date,
            end_date,
        } => (
            "all_day",
            Some(start_date.as_str()),
            Some(end_date.as_str()),
            None,
            None,
        ),
        Schedule::Timed { start_at, end_at } => ("timed", None, None, Some(*start_at), *end_at),
    }
}

fn get_todo_by_id(conn: &Connection, id: &str) -> Result<Todo, DomainError> {
    conn.query_row(
        "SELECT id, title, notes, link, kind, important, urgent,
                schedule_kind, start_date, end_date, start_at, end_at,
                remind_before_minutes, completed_at, source_id, external_id,
                sort_order, created_at, updated_at
         FROM todos WHERE id = ?1",
        params![id],
        map_todo_row,
    )
    .optional()?
    .ok_or_else(|| DomainError::NotFound(format!("todo {id}")))
}

fn map_todo_row(row: &Row<'_>) -> rusqlite::Result<Todo> {
    let kind_str: String = row.get(4)?;
    let kind = TodoKind::from_db(&kind_str).unwrap_or(TodoKind::Task);
    let schedule_kind: String = row.get(7)?;
    let schedule = match schedule_kind.as_str() {
        "all_day" => Schedule::AllDay {
            start_date: row.get::<_, String>(8)?,
            end_date: row.get::<_, String>(9)?,
        },
        "timed" => Schedule::Timed {
            start_at: row.get::<_, i64>(10)?,
            end_at: row.get::<_, Option<i64>>(11)?,
        },
        _ => Schedule::None,
    };

    Ok(Todo {
        id: row.get(0)?,
        title: row.get(1)?,
        notes: row.get(2)?,
        link: row.get(3)?,
        kind,
        important: row.get::<_, i64>(5)? != 0,
        urgent: row.get::<_, i64>(6)? != 0,
        schedule,
        remind_before_minutes: row.get::<_, Option<i64>>(12)?.map(|v| v as u16),
        completed_at: row.get(13)?,
        source_id: row.get(14)?,
        external_id: row.get(15)?,
        sort_order: row.get(16)?,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meeting_auto_complete_is_one_shot_and_reversible() {
        let db = Database::open_in_memory().unwrap();
        let todo = db
            .create_todo(CreateTodoInput {
                title: "Weekly Sync".into(),
                notes: "".into(),
                link: "".into(),
                kind: TodoKind::Meeting,
                important: true,
                urgent: false,
                schedule: Schedule::Timed {
                    start_at: 1000,
                    end_at: Some(2000),
                },
                remind_before_minutes: None,
            })
            .unwrap();
        assert_eq!(todo.remind_before_minutes, Some(10));
        assert!(todo.completed_at.is_none());

        // End time passed -> auto-completes once
        assert_eq!(db.auto_complete_ended_meetings(2500).unwrap(), 1);
        let after = db.list_todos(true).unwrap();
        assert!(after[0].completed_at.is_some());

        // User manually unchecks -> stays unchecked even on future ticks
        db.toggle_todo_complete(&todo.id, false).unwrap();
        assert_eq!(db.auto_complete_ended_meetings(3000).unwrap(), 0);
        let final_state = db.list_todos(true).unwrap();
        assert!(final_state[0].completed_at.is_none());
    }

    #[test]
    fn reminders_do_not_backfill_and_refire_after_reschedule() {
        let db = Database::open_in_memory().unwrap();
        // Missed reminder (trigger at 1000 - 600 = 400, now = 1000)
        db.create_todo(CreateTodoInput {
            title: "Old Meeting".into(),
            notes: "".into(),
            link: "".into(),
            kind: TodoKind::Meeting,
            important: false,
            urgent: false,
            schedule: Schedule::Timed {
                start_at: 1000,
                end_at: Some(2000),
            },
            remind_before_minutes: Some(Some(10)),
        })
        .unwrap();
        assert_eq!(db.silence_missed_reminders(1000).unwrap(), 1);
        assert!(db.pop_due_reminders(1000).unwrap().is_empty());

        // Upcoming reminder (trigger at 5000 - 600 = 4400)
        let upcoming = db
            .create_todo(CreateTodoInput {
                title: "Upcoming Review".into(),
                notes: "".into(),
                link: "".into(),
                kind: TodoKind::Meeting,
                important: true,
                urgent: true,
                schedule: Schedule::Timed {
                    start_at: 5000,
                    end_at: Some(6000),
                },
                remind_before_minutes: Some(Some(10)),
            })
            .unwrap();

        let fired = db.pop_due_reminders(4410).unwrap();
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].id, upcoming.id);
        // Same window does not fire twice
        assert!(db.pop_due_reminders(4420).unwrap().is_empty());

        // Reschedule to 8000 (trigger at 7400) -> fires again
        db.update_todo(UpdateTodoInput {
            id: upcoming.id.clone(),
            title: None,
            notes: None,
            link: None,
            kind: None,
            important: None,
            urgent: None,
            schedule: Some(Schedule::Timed {
                start_at: 8000,
                end_at: Some(9000),
            }),
            remind_before_minutes: None,
        })
        .unwrap();
        assert_eq!(db.pop_due_reminders(7405).unwrap().len(), 1);
    }

    #[test]
    fn crud_settings_and_source_deletion_preserve_completed_history() {
        let db = Database::open_in_memory().unwrap();

        // 1. Settings round-trip
        let mut s = db.get_settings().unwrap();
        s.window.opacity = 0.75;
        s.general.autostart = true;
        s.reminders.default_meeting_minutes = Some(15);
        db.save_settings(&s).unwrap();
        let reloaded = db.get_settings().unwrap();
        assert!((reloaded.window.opacity - 0.75).abs() < f64::EPSILON);
        assert!(reloaded.general.autostart);
        assert_eq!(reloaded.reminders.default_meeting_minutes, Some(15));

        // 2. Todo CRUD + schedule downgrade clears reminder
        let t = db
            .create_todo(CreateTodoInput {
                title: "Timed Task".into(),
                notes: "Initial".into(),
                link: "https://example.com/spec".into(),
                kind: TodoKind::Task,
                important: true,
                urgent: false,
                schedule: Schedule::Timed {
                    start_at: 10_000,
                    end_at: Some(13_600),
                },
                remind_before_minutes: Some(Some(30)),
            })
            .unwrap();
        assert_eq!(t.remind_before_minutes, Some(30));

        let downgraded = db
            .update_todo(UpdateTodoInput {
                id: t.id.clone(),
                title: Some("All-day Task".into()),
                notes: None,
                link: None,
                kind: None,
                important: None,
                urgent: Some(true),
                schedule: Some(Schedule::AllDay {
                    start_date: "2026-12-20".into(),
                    end_date: "2026-12-21".into(),
                }),
                remind_before_minutes: None,
            })
            .unwrap();
        assert_eq!(downgraded.title, "All-day Task");
        assert!(downgraded.important && downgraded.urgent);
        assert_eq!(downgraded.remind_before_minutes, None);

        db.delete_todo(&t.id).unwrap();
        assert!(db.list_todos(true).unwrap().is_empty());

        // 3. Source deletion removes uncompleted todos and keeps completed detached
        let src = db
            .create_source(CreateSourceInput {
                name: "Push Test".into(),
                source_type: SourceType::LocalPush,
                enabled: true,
                config_json: serde_json::json!({}),
            })
            .unwrap();
        crate::sync::SyncEngine::apply_payload(
            &db,
            &src.id,
            crate::sync::SyncPayload::FullSnapshot(vec![
                crate::sync::ExternalTodo {
                    external_id: "done-1".into(),
                    title: "Done Item".into(),
                    notes: "".into(),
                    link: "".into(),
                    kind: TodoKind::Task,
                    schedule: Schedule::None,
                    important: None,
                    urgent: None,
                },
                crate::sync::ExternalTodo {
                    external_id: "open-1".into(),
                    title: "Open Item".into(),
                    notes: "".into(),
                    link: "".into(),
                    kind: TodoKind::Task,
                    schedule: Schedule::None,
                    important: None,
                    urgent: None,
                },
            ]),
            false,
            false,
        )
        .unwrap();

        let all = db.list_todos(true).unwrap();
        let done_item = all.iter().find(|x| x.external_id.as_deref() == Some("done-1")).unwrap();
        db.toggle_todo_complete(&done_item.id, true).unwrap();

        db.delete_source(&src.id).unwrap();
        let remaining = db.list_todos(true).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].title, "Done Item");
        assert!(remaining[0].source_id.is_none());
        assert!(remaining[0].external_id.is_none());
    }

    #[test]
    fn migration_v2_allows_outlook_local_source() {
        let db = Database::open_in_memory().unwrap();
        let src = db
            .create_source(CreateSourceInput {
                name: "Classic Outlook".into(),
                source_type: SourceType::OutlookLocal,
                enabled: true,
                config_json: serde_json::json!({
                    "poll_interval_minutes": 10,
                    "show_in_todos": true
                }),
            })
            .unwrap();
        assert_eq!(src.source_type, SourceType::OutlookLocal);
        let fetched = db.get_source(&src.id).unwrap();
        assert_eq!(fetched.source_type, SourceType::OutlookLocal);
    }
}
