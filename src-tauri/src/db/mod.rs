use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use uuid::Uuid;

use crate::domain::{
    compute_next_schedule, normalize_and_validate_links, normalize_and_validate_recurrence,
    validate_todo_fields, AppSettings, CreateSourceInput, CreateTodoInput, DomainError,
    RecurrenceRule, ReminderSettings, Schedule, SourceType, SourceView, Todo, TodoKind, TodoLink,
    UpdateSourceInput, UpdateTodoInput, WindowSettings,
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
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA cache_size = -1024;
             PRAGMA wal_autocheckpoint = 200;
             PRAGMA temp_store = FILE;",
        )?;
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

        // Migration v4: add `parent_id` self-referencing foreign key for multi-level tasks
        let applied_v4: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = 4",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if applied_v4.is_none() {
            let has_parent_id: bool = conn
                .prepare("PRAGMA table_info(todos)")?
                .query_map([], |r| r.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == "parent_id");
            let tx = conn.unchecked_transaction()?;
            if !has_parent_id {
                tx.execute_batch(
                    "ALTER TABLE todos ADD COLUMN parent_id TEXT REFERENCES todos(id) ON DELETE CASCADE;",
                )?;
            }
            tx.execute_batch(
                "CREATE INDEX IF NOT EXISTS idx_todos_parent_id ON todos(parent_id);",
            )?;
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (4, ?1)",
                params![Utc::now().timestamp()],
            )?;
            tx.commit()?;
        }

        // Migration v5: add `recurrence_json` for recurring tasks/meetings
        let applied_v5: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = 5",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if applied_v5.is_none() {
            let has_recurrence: bool = conn
                .prepare("PRAGMA table_info(todos)")?
                .query_map([], |r| r.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == "recurrence_json");
            let tx = conn.unchecked_transaction()?;
            if !has_recurrence {
                tx.execute_batch("ALTER TABLE todos ADD COLUMN recurrence_json TEXT;")?;
            }
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (5, ?1)",
                params![Utc::now().timestamp()],
            )?;
            tx.commit()?;
        }

        // Migration v6: add `sources.etag` for HTTP 304 conditional sync & partial index for pending reminders
        let applied_v6: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = 6",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if applied_v6.is_none() {
            let has_etag: bool = conn
                .prepare("PRAGMA table_info(sources)")?
                .query_map([], |r| r.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == "etag");
            let tx = conn.unchecked_transaction()?;
            if !has_etag {
                tx.execute_batch("ALTER TABLE sources ADD COLUMN etag TEXT;")?;
            }
            tx.execute_batch(
                "CREATE INDEX IF NOT EXISTS idx_todos_pending_reminders
                 ON todos (start_at)
                 WHERE schedule_kind = 'timed'
                   AND completed_at IS NULL
                   AND remind_before_minutes IS NOT NULL;",
            )?;
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (6, ?1)",
                params![Utc::now().timestamp()],
            )?;
            tx.commit()?;
        }

        // Migration v7: add `links_json` for labeled multi-link support on todos
        let applied_v7: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = 7",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if applied_v7.is_none() {
            let has_links_json: bool = conn
                .prepare("PRAGMA table_info(todos)")?
                .query_map([], |r| r.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == "links_json");
            let tx = conn.unchecked_transaction()?;
            if !has_links_json {
                tx.execute_batch(
                    "ALTER TABLE todos ADD COLUMN links_json TEXT NOT NULL DEFAULT '[]';",
                )?;
            }
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (7, ?1)",
                params![Utc::now().timestamp()],
            )?;
            tx.commit()?;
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
                        sort_order, created_at, updated_at, parent_id, recurrence_json, links_json
                 FROM todos
                 ORDER BY CASE WHEN sort_order > 0 THEN 0 ELSE 1 END, sort_order ASC, created_at DESC"
            } else {
                "SELECT id, title, notes, link, kind, important, urgent,
                        schedule_kind, start_date, end_date, start_at, end_at,
                        remind_before_minutes, completed_at, source_id, external_id,
                        sort_order, created_at, updated_at, parent_id, recurrence_json, links_json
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
        let (primary_link, links) =
            normalize_and_validate_links(&input.link, input.links.as_deref())?;
        validate_todo_fields(&input.title, &primary_link, input.kind, &input.schedule, remind)?;
        let links_json = serde_json::to_string(&links)?;
        let recurrence = normalize_and_validate_recurrence(input.recurrence, &input.schedule)?;
        let recurrence_json = recurrence
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;

        let parent_id = input
            .parent_id
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty());

        let now = Utc::now().timestamp();
        let id = Uuid::now_v7().to_string();
        let (sk, sd, ed, sa, ea) = schedule_to_columns(&input.schedule);

        self.with_conn(|conn| {
            if let Some(ref pid) = parent_id {
                validate_parent_id(conn, None, pid)?;
            }
            conn.execute(
                "INSERT INTO todos (
                    id, parent_id, title, notes, link, links_json, kind, important, urgent,
                    schedule_kind, start_date, end_date, start_at, end_at,
                    recurrence_json, remind_before_minutes, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                params![
                    id,
                    parent_id,
                    input.title.trim(),
                    input.notes,
                    primary_link,
                    links_json,
                    input.kind.as_str(),
                    i64::from(input.important),
                    i64::from(input.urgent),
                    sk,
                    sd,
                    ed,
                    sa,
                    ea,
                    recurrence_json,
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
            let parent_id = match input.parent_id {
                None => current.parent_id,
                Some(None) => None,
                Some(Some(raw)) => {
                    let trimmed = raw.trim().to_string();
                    if trimmed.is_empty() {
                        None
                    } else {
                        validate_parent_id(conn, Some(&input.id), &trimmed)?;
                        Some(trimmed)
                    }
                }
            };
            let title = input.title.unwrap_or(current.title);
            let notes = input.notes.unwrap_or(current.notes);
            let (link, links) = if let Some(raw_links) = input.links {
                normalize_and_validate_links("", Some(&raw_links))?
            } else if let Some(raw_link) = input.link {
                normalize_and_validate_links(&raw_link, None)?
            } else {
                (current.link, current.links)
            };
            let links_json = serde_json::to_string(&links)?;
            let kind = input.kind.unwrap_or(current.kind);
            let important = input.important.unwrap_or(current.important);
            let urgent = input.urgent.unwrap_or(current.urgent);
            let schedule = input.schedule.unwrap_or(current.schedule);
            let raw_recurrence = match input.recurrence {
                None => current.recurrence,
                Some(explicit) => explicit,
            };
            let recurrence = normalize_and_validate_recurrence(raw_recurrence, &schedule)?;
            let recurrence_json = recurrence
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?;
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
                 SET parent_id = ?2, title = ?3, notes = ?4, link = ?5, links_json = ?6, kind = ?7,
                     important = ?8, urgent = ?9,
                     schedule_kind = ?10, start_date = ?11, end_date = ?12,
                     start_at = ?13, end_at = ?14, recurrence_json = ?15,
                     remind_before_minutes = ?16, updated_at = ?17
                 WHERE id = ?1",
                params![
                    input.id,
                    parent_id,
                    title.trim(),
                    notes,
                    link.trim(),
                    links_json,
                    kind.as_str(),
                    i64::from(important),
                    i64::from(urgent),
                    sk,
                    sd,
                    ed,
                    sa,
                    ea,
                    recurrence_json,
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
            let tx = conn.unchecked_transaction()?;
            let current = get_todo_by_id(&tx, id)?;

            if completed {
                if let Some(ref rule) = current.recurrence {
                    // Mark current occurrence completed and detach recurrence rule from history
                    tx.execute(
                        "UPDATE todos SET completed_at = ?2, recurrence_json = NULL, updated_at = ?3 WHERE id = ?1",
                        params![id, completed_at, now],
                    )?;
                    if let Some(next_sched) = compute_next_schedule(&current.schedule, rule) {
                        spawn_next_recurring_todo(&tx, &current, &next_sched, rule, now)?;
                    }
                } else {
                    tx.execute(
                        "UPDATE todos SET completed_at = ?2, updated_at = ?3 WHERE id = ?1",
                        params![id, completed_at, now],
                    )?;
                }
            } else {
                tx.execute(
                    "UPDATE todos SET completed_at = NULL, updated_at = ?2 WHERE id = ?1",
                    params![id, now],
                )?;
            }

            let updated = get_todo_by_id(&tx, id)?;
            tx.commit()?;
            Ok(updated)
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

    pub fn reschedule_todos(&self, items: &[(String, Schedule)]) -> Result<usize, DomainError> {
        if items.is_empty() {
            return Ok(0);
        }
        let now = Utc::now().timestamp();
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            let mut updated = 0usize;
            for (id, schedule) in items {
                let current = match get_todo_by_id(&tx, id) {
                    Ok(t) => t,
                    Err(DomainError::NotFound(_)) => continue,
                    Err(e) => return Err(e),
                };
                let remind = if matches!(schedule, Schedule::Timed { .. }) {
                    current.remind_before_minutes
                } else {
                    None
                };
                validate_todo_fields(
                    &current.title,
                    &current.link,
                    current.kind,
                    schedule,
                    remind,
                )?;
                let (sk, sd, ed, sa, ea) = schedule_to_columns(schedule);
                let affected = tx.execute(
                    "UPDATE todos
                     SET schedule_kind = ?2,
                         start_date = ?3,
                         end_date = ?4,
                         start_at = ?5,
                         end_at = ?6,
                         remind_before_minutes = ?7,
                         updated_at = ?8
                     WHERE id = ?1",
                    params![
                        id,
                        sk,
                        sd,
                        ed,
                        sa,
                        ea,
                        remind.map(i64::from),
                        now,
                    ],
                )?;
                updated += affected;
            }
            tx.commit()?;
            Ok(updated)
        })
    }

    /// One-shot auto-complete for ended meetings (respects manual undo).
    /// Also rolls forward recurring meetings to their next scheduled occurrence.
    pub fn auto_complete_ended_meetings(&self, now_utc: i64) -> Result<usize, DomainError> {
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            let mut stmt = tx.prepare(
                "SELECT id, title, notes, link, kind, important, urgent,
                        schedule_kind, start_date, end_date, start_at, end_at,
                        remind_before_minutes, completed_at, source_id, external_id,
                        sort_order, created_at, updated_at, parent_id, recurrence_json, links_json
                 FROM todos
                 WHERE kind = 'meeting'
                   AND completed_at IS NULL
                   AND end_at IS NOT NULL
                   AND end_at <= ?1
                   AND recurrence_json IS NOT NULL
                   AND (auto_completed_for_end_at IS NULL OR auto_completed_for_end_at != end_at)",
            )?;
            let recurring_ended: Vec<Todo> = stmt
                .query_map(params![now_utc], map_todo_row)?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            let count = tx.execute(
                "UPDATE todos
                 SET completed_at = ?1,
                     auto_completed_for_end_at = end_at,
                     recurrence_json = NULL,
                     updated_at = ?1
                 WHERE kind = 'meeting'
                   AND completed_at IS NULL
                   AND end_at IS NOT NULL
                   AND end_at <= ?1
                   AND (auto_completed_for_end_at IS NULL OR auto_completed_for_end_at != end_at)",
                params![now_utc],
            )?;

            for meeting in &recurring_ended {
                if let Some(ref rule) = meeting.recurrence {
                    if let Some(next_sched) = compute_next_schedule(&meeting.schedule, rule) {
                        spawn_next_recurring_todo(&tx, meeting, &next_sched, rule, now_utc)?;
                    }
                }
            }

            tx.commit()?;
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
                        sort_order, created_at, updated_at, parent_id, recurrence_json, links_json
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

    pub fn get_window_settings(&self) -> Result<WindowSettings, DomainError> {
        self.with_conn(|conn| {
            if let Some(raw) = get_setting_raw(conn, "window")? {
                Ok(serde_json::from_str(&raw)?)
            } else {
                Ok(WindowSettings::default())
            }
        })
    }

    pub fn save_window_settings(&self, window: &WindowSettings) -> Result<(), DomainError> {
        let serialized = serde_json::to_string(window)?;
        self.with_conn(|conn| put_setting_raw(conn, "window", &serialized))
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
            if let Some(raw) = get_setting_raw(conn, "sync_rules")? {
                settings.sync_rules = serde_json::from_str(&raw)?;
            }
            if let Some(raw) = get_setting_raw(conn, "ai")? {
                settings.ai = serde_json::from_str(&raw)?;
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
            put_setting_raw(
                &tx,
                "sync_rules",
                &serde_json::to_string(&settings.sync_rules)?,
            )?;
            put_setting_raw(&tx, "ai", &serde_json::to_string(&settings.ai)?)?;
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
        let config_changed = input.config_json.is_some();
        let config_json = input.config_json.unwrap_or(current.config_json);
        let cfg_str = serde_json::to_string(&config_json)?;
        let now = Utc::now().timestamp();

        self.with_conn(|conn| {
            if config_changed {
                conn.execute(
                    "UPDATE sources
                     SET name = ?2, enabled = ?3, config_json = ?4, etag = NULL, updated_at = ?5
                     WHERE id = ?1",
                    params![input.id, name.trim(), i64::from(enabled), cfg_str, now],
                )?;
            } else {
                conn.execute(
                    "UPDATE sources
                     SET name = ?2, enabled = ?3, config_json = ?4, updated_at = ?5
                     WHERE id = ?1",
                    params![input.id, name.trim(), i64::from(enabled), cfg_str, now],
                )?;
            }
            Ok(())
        })?;
        self.get_source(&input.id)
    }

    pub fn get_source_etag(&self, id: &str) -> Result<Option<String>, DomainError> {
        self.with_conn(|conn| {
            let etag: Option<Option<String>> = conn
                .query_row(
                    "SELECT etag FROM sources WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(etag.flatten().filter(|s| !s.trim().is_empty()))
        })
    }

    pub fn set_source_etag(&self, id: &str, etag: Option<&str>) -> Result<(), DomainError> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE sources SET etag = ?2 WHERE id = ?1",
                params![id, etag],
            )?;
            Ok(())
        })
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

fn validate_parent_id(
    conn: &Connection,
    self_id: Option<&str>,
    parent_id: &str,
) -> Result<(), DomainError> {
    if let Some(sid) = self_id {
        if sid == parent_id {
            return Err(DomainError::Validation(
                "a todo cannot be its own parent".into(),
            ));
        }
    }
    let mut visited = std::collections::HashSet::new();
    let mut cursor = Some(parent_id.to_string());
    let mut first = true;
    while let Some(curr) = cursor {
        if !visited.insert(curr.clone()) {
            return Err(DomainError::Validation(
                "parent relationship cycle detected".into(),
            ));
        }
        if let Some(sid) = self_id {
            if curr == sid {
                return Err(DomainError::Validation(
                    "cannot set a descendant as parent".into(),
                ));
            }
        }
        let next: Option<Option<String>> = conn
            .query_row(
                "SELECT parent_id FROM todos WHERE id = ?1",
                params![curr],
                |r| r.get(0),
            )
            .optional()?;
        match next {
            None => {
                if first {
                    return Err(DomainError::NotFound(format!("parent todo {parent_id}")));
                }
                break;
            }
            Some(parent_opt) => {
                first = false;
                cursor = parent_opt;
            }
        }
    }
    Ok(())
}

fn spawn_next_recurring_todo(
    conn: &Connection,
    current: &Todo,
    next_schedule: &Schedule,
    rule: &RecurrenceRule,
    now: i64,
) -> Result<(), DomainError> {
    let next_id = Uuid::now_v7().to_string();
    let (sk, sd, ed, sa, ea) = schedule_to_columns(next_schedule);
    let recurrence_json = serde_json::to_string(rule)?;
    let links_json = serde_json::to_string(&current.links)?;
    conn.execute(
        "INSERT INTO todos (
            id, parent_id, title, notes, link, links_json, kind, important, urgent,
            schedule_kind, start_date, end_date, start_at, end_at,
            recurrence_json, remind_before_minutes, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            next_id,
            current.parent_id,
            current.title,
            current.notes,
            current.link,
            links_json,
            current.kind.as_str(),
            i64::from(current.important),
            i64::from(current.urgent),
            sk,
            sd,
            ed,
            sa,
            ea,
            recurrence_json,
            current.remind_before_minutes.map(i64::from),
            now,
            now,
        ],
    )?;
    Ok(())
}

fn get_todo_by_id(conn: &Connection, id: &str) -> Result<Todo, DomainError> {
    conn.query_row(
        "SELECT id, title, notes, link, kind, important, urgent,
                schedule_kind, start_date, end_date, start_at, end_at,
                remind_before_minutes, completed_at, source_id, external_id,
                sort_order, created_at, updated_at, parent_id, recurrence_json, links_json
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
    let recurrence_raw: Option<String> = row.get(20)?;
    let recurrence = recurrence_raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<RecurrenceRule>(s).ok());
    let link: String = row.get(3)?;
    let links_raw: Option<String> = row.get(21)?;
    let mut links: Vec<TodoLink> = links_raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<Vec<TodoLink>>(s).ok())
        .unwrap_or_default();
    if links.is_empty() && !link.trim().is_empty() {
        links.push(TodoLink {
            label: String::new(),
            url: link.trim().to_string(),
            is_primary: true,
        });
    } else if !links.is_empty() && !links.iter().any(|l| l.is_primary) {
        let primary_idx = links
            .iter()
            .position(|l| l.url.trim() == link.trim())
            .unwrap_or(0);
        links[primary_idx].is_primary = true;
    }

    Ok(Todo {
        id: row.get(0)?,
        parent_id: row.get(19)?,
        title: row.get(1)?,
        notes: row.get(2)?,
        link,
        links,
        kind,
        important: row.get::<_, i64>(5)? != 0,
        urgent: row.get::<_, i64>(6)? != 0,
        schedule,
        recurrence,
        remind_before_minutes: row.get::<_, Option<i64>>(12)?.map(|v| v as u16),
        completed_at: row.get(13)?,
        source_id: row.get(14)?,
        external_id: row.get(15)?,
        sort_order: row.get(16)?,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
    })
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SourceBackupRow {
    pub id: String,
    pub name: String,
    pub source_type: String,
    pub enabled: bool,
    pub config_json: serde_json::Value,
    pub last_sync_at: Option<i64>,
    pub last_sync_status: Option<String>,
    pub last_sync_error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TodoBackupRow {
    pub id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub notes: String,
    pub link: String,
    #[serde(default)]
    pub links_json: Option<String>,
    pub kind: String,
    pub important: bool,
    pub urgent: bool,
    pub schedule_kind: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub start_at: Option<i64>,
    pub end_at: Option<i64>,
    pub recurrence_json: Option<String>,
    pub remind_before_minutes: Option<i64>,
    pub reminded_for_start_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub auto_completed_for_end_at: Option<i64>,
    pub source_id: Option<String>,
    pub external_id: Option<String>,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BackupSnapshot {
    pub version: u32,
    pub exported_at: i64,
    pub settings: AppSettings,
    pub sources: Vec<SourceBackupRow>,
    pub todos: Vec<TodoBackupRow>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RestoreBackupReport {
    pub sources_restored: usize,
    pub todos_restored: usize,
}

impl Database {
    pub fn export_backup_json(&self) -> Result<String, DomainError> {
        let settings = self.get_settings()?;
        let (sources, todos) = self.with_conn(|conn| {
            let mut s_stmt = conn.prepare(
                "SELECT id, name, source_type, enabled, config_json,
                        last_sync_at, last_sync_status, last_sync_error,
                        created_at, updated_at
                 FROM sources
                 ORDER BY created_at ASC",
            )?;
            let sources: Vec<SourceBackupRow> = s_stmt
                .query_map([], |r| {
                    let cfg_str: String = r.get(4)?;
                    let config_json = serde_json::from_str(&cfg_str)
                        .unwrap_or_else(|_| serde_json::json!({}));
                    Ok(SourceBackupRow {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        source_type: r.get(2)?,
                        enabled: r.get::<_, i64>(3)? != 0,
                        config_json,
                        last_sync_at: r.get(5)?,
                        last_sync_status: r.get(6)?,
                        last_sync_error: r.get(7)?,
                        created_at: r.get(8)?,
                        updated_at: r.get(9)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let mut t_stmt = conn.prepare(
                "SELECT id, parent_id, title, notes, link, kind, important, urgent,
                        schedule_kind, start_date, end_date, start_at, end_at,
                        recurrence_json, remind_before_minutes, reminded_for_start_at,
                        completed_at, auto_completed_for_end_at, source_id, external_id,
                        sort_order, created_at, updated_at, links_json
                 FROM todos
                 ORDER BY created_at ASC",
            )?;
            let todos: Vec<TodoBackupRow> = t_stmt
                .query_map([], |r| {
                    Ok(TodoBackupRow {
                        id: r.get(0)?,
                        parent_id: r.get(1)?,
                        title: r.get(2)?,
                        notes: r.get(3)?,
                        link: r.get(4)?,
                        links_json: r.get(23)?,
                        kind: r.get(5)?,
                        important: r.get::<_, i64>(6)? != 0,
                        urgent: r.get::<_, i64>(7)? != 0,
                        schedule_kind: r.get(8)?,
                        start_date: r.get(9)?,
                        end_date: r.get(10)?,
                        start_at: r.get(11)?,
                        end_at: r.get(12)?,
                        recurrence_json: r.get(13)?,
                        remind_before_minutes: r.get(14)?,
                        reminded_for_start_at: r.get(15)?,
                        completed_at: r.get(16)?,
                        auto_completed_for_end_at: r.get(17)?,
                        source_id: r.get(18)?,
                        external_id: r.get(19)?,
                        sort_order: r.get(20)?,
                        created_at: r.get(21)?,
                        updated_at: r.get(22)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            Ok((sources, todos))
        })?;

        let snapshot = BackupSnapshot {
            version: 1,
            exported_at: Utc::now().timestamp(),
            settings,
            sources,
            todos,
        };
        Ok(serde_json::to_string_pretty(&snapshot)?)
    }

    pub fn restore_backup_json(&self, raw_json: &str) -> Result<RestoreBackupReport, DomainError> {
        let snapshot: BackupSnapshot = serde_json::from_str(raw_json).map_err(|e| {
            DomainError::Validation(format!("Invalid backup JSON format: {e}"))
        })?;
        if snapshot.version != 1 {
            return Err(DomainError::Validation(format!(
                "Unsupported backup version: {}",
                snapshot.version
            )));
        }
        crate::net::validate_proxy_settings(&snapshot.settings.proxy)?;
        crate::domain::validate_sync_rules(&snapshot.settings.sync_rules)?;

        let sources_count = snapshot.sources.len();
        let todos_count = snapshot.todos.len();

        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
        let restore_res: Result<(), DomainError> = (|| {
            let tx = conn.unchecked_transaction()?;
            tx.execute("DELETE FROM todos", [])?;
            tx.execute("DELETE FROM sources", [])?;

            for s in &snapshot.sources {
                tx.execute(
                    "INSERT INTO sources (
                        id, name, source_type, enabled, config_json,
                        last_sync_at, last_sync_status, last_sync_error,
                        created_at, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        s.id,
                        s.name,
                        s.source_type,
                        i64::from(s.enabled),
                        serde_json::to_string(&s.config_json)?,
                        s.last_sync_at,
                        s.last_sync_status,
                        s.last_sync_error,
                        s.created_at,
                        s.updated_at,
                    ],
                )?;
            }

            for t in &snapshot.todos {
                let resolved_links_json = t.links_json.clone().unwrap_or_else(|| {
                    if t.link.trim().is_empty() {
                        "[]".to_string()
                    } else {
                        serde_json::to_string(&vec![TodoLink {
                            label: String::new(),
                            url: t.link.trim().to_string(),
                            is_primary: true,
                        }])
                        .unwrap_or_else(|_| "[]".to_string())
                    }
                });
                tx.execute(
                    "INSERT INTO todos (
                        id, parent_id, title, notes, link, links_json, kind, important, urgent,
                        schedule_kind, start_date, end_date, start_at, end_at,
                        recurrence_json, remind_before_minutes, reminded_for_start_at,
                        completed_at, auto_completed_for_end_at, source_id, external_id,
                        sort_order, created_at, updated_at
                     ) VALUES (
                        ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                        ?10, ?11, ?12, ?13, ?14,
                        ?15, ?16, ?17,
                        ?18, ?19, ?20, ?21,
                        ?22, ?23, ?24
                     )",
                    params![
                        t.id,
                        t.parent_id,
                        t.title,
                        t.notes,
                        t.link,
                        resolved_links_json,
                        t.kind,
                        i64::from(t.important),
                        i64::from(t.urgent),
                        t.schedule_kind,
                        t.start_date,
                        t.end_date,
                        t.start_at,
                        t.end_at,
                        t.recurrence_json,
                        t.remind_before_minutes,
                        t.reminded_for_start_at,
                        t.completed_at,
                        t.auto_completed_for_end_at,
                        t.source_id,
                        t.external_id,
                        t.sort_order,
                        t.created_at,
                        t.updated_at,
                    ],
                )?;
            }

            put_setting_raw(&tx, "window", &serde_json::to_string(&snapshot.settings.window)?)?;
            put_setting_raw(
                &tx,
                "reminders",
                &serde_json::to_string(&snapshot.settings.reminders)?,
            )?;
            put_setting_raw(
                &tx,
                "general",
                &serde_json::to_string(&snapshot.settings.general)?,
            )?;
            put_setting_raw(
                &tx,
                "local_push",
                &serde_json::to_string(&snapshot.settings.local_push)?,
            )?;
            put_setting_raw(&tx, "proxy", &serde_json::to_string(&snapshot.settings.proxy)?)?;
            put_setting_raw(
                &tx,
                "sync_rules",
                &serde_json::to_string(&snapshot.settings.sync_rules)?,
            )?;
            put_setting_raw(&tx, "ai", &serde_json::to_string(&snapshot.settings.ai)?)?;

            tx.commit()?;
            Ok(())
        })();
        let _ = conn.execute_batch("PRAGMA foreign_keys = ON;");
        restore_res?;

        Ok(RestoreBackupReport {
            sources_restored: sources_count,
            todos_restored: todos_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meeting_auto_complete_is_one_shot_and_reversible() {
        let db = Database::open_in_memory().unwrap();
        let todo = db
            .create_todo(CreateTodoInput {
                parent_id: None,
                title: "Weekly Sync".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Meeting,
                important: true,
                urgent: false,
                schedule: Schedule::Timed {
                    start_at: 1000,
                    end_at: Some(2000),
                },
                recurrence: None,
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
            parent_id: None,
            title: "Old Meeting".into(),
            notes: "".into(),
            link: "".into(),
            links: None,
            kind: TodoKind::Meeting,
            important: false,
            urgent: false,
            schedule: Schedule::Timed {
                start_at: 1000,
                end_at: Some(2000),
            },
            recurrence: None,
            remind_before_minutes: Some(Some(10)),
        })
        .unwrap();
        assert_eq!(db.silence_missed_reminders(1000).unwrap(), 1);
        assert!(db.pop_due_reminders(1000).unwrap().is_empty());

        // Upcoming reminder (trigger at 5000 - 600 = 4400)
        let upcoming = db
            .create_todo(CreateTodoInput {
                parent_id: None,
                title: "Upcoming Review".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Meeting,
                important: true,
                urgent: true,
                schedule: Schedule::Timed {
                    start_at: 5000,
                    end_at: Some(6000),
                },
                recurrence: None,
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
            parent_id: None,
            title: None,
            notes: None,
            link: None,
            links: None,
            kind: None,
            important: None,
            urgent: None,
            schedule: Some(Schedule::Timed {
                start_at: 8000,
                end_at: Some(9000),
            }),
            recurrence: None,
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
                parent_id: None,
                title: "Timed Task".into(),
                notes: "Initial".into(),
                link: "https://example.com/spec".into(),
                links: None,
                kind: TodoKind::Task,
                important: true,
                urgent: false,
                schedule: Schedule::Timed {
                    start_at: 10_000,
                    end_at: Some(13_600),
                },
                recurrence: None,
                remind_before_minutes: Some(Some(30)),
            })
            .unwrap();
        assert_eq!(t.remind_before_minutes, Some(30));

        let downgraded = db
            .update_todo(UpdateTodoInput {
                id: t.id.clone(),
                parent_id: None,
                title: Some("All-day Task".into()),
                notes: None,
                link: None,
                links: None,
                kind: None,
                important: None,
                urgent: Some(true),
                schedule: Some(Schedule::AllDay {
                    start_date: "2026-12-20".into(),
                    end_date: "2026-12-21".into(),
                }),
                recurrence: None,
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
                    match_body: String::new(),
                    link: "".into(),
                    links: Vec::new(),
                    kind: TodoKind::Task,
                    schedule: Schedule::None,
                    important: None,
                    urgent: None,
                },
                crate::sync::ExternalTodo {
                    external_id: "open-1".into(),
                    title: "Open Item".into(),
                    notes: "".into(),
                    match_body: String::new(),
                    link: "".into(),
                    links: Vec::new(),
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

    #[test]
    fn multi_level_subtasks_cycle_prevention_and_cascade_delete() {
        let db = Database::open_in_memory().unwrap();
        let root = db
            .create_todo(CreateTodoInput {
                parent_id: None,
                title: "Project Launch".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Task,
                important: true,
                urgent: true,
                schedule: Schedule::None,
                recurrence: None,
                remind_before_minutes: None,
            })
            .unwrap();
        let child = db
            .create_todo(CreateTodoInput {
                parent_id: Some(root.id.clone()),
                title: "Write Docs".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Task,
                important: true,
                urgent: false,
                schedule: Schedule::AllDay {
                    start_date: "2026-12-23".into(),
                    end_date: "2026-12-23".into(),
                },
                recurrence: None,
                remind_before_minutes: None,
            })
            .unwrap();
        let grandchild = db
            .create_todo(CreateTodoInput {
                parent_id: Some(child.id.clone()),
                title: "Draft API Section".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Task,
                important: false,
                urgent: false,
                schedule: Schedule::None,
                recurrence: None,
                remind_before_minutes: None,
            })
            .unwrap();

        assert_eq!(child.parent_id.as_deref(), Some(root.id.as_str()));
        assert_eq!(grandchild.parent_id.as_deref(), Some(child.id.as_str()));

        // Self-parent rejected
        let self_err = db.update_todo(UpdateTodoInput {
            id: root.id.clone(),
            parent_id: Some(Some(root.id.clone())),
            title: None,
            notes: None,
            link: None,
            links: None,
            kind: None,
            important: None,
            urgent: None,
            schedule: None,
            recurrence: None,
            remind_before_minutes: None,
        });
        assert!(matches!(self_err, Err(DomainError::Validation(_))));

        // Cycle rejected: root -> grandchild
        let cycle_err = db.update_todo(UpdateTodoInput {
            id: root.id.clone(),
            parent_id: Some(Some(grandchild.id.clone())),
            title: None,
            notes: None,
            link: None,
            links: None,
            kind: None,
            important: None,
            urgent: None,
            schedule: None,
            recurrence: None,
            remind_before_minutes: None,
        });
        assert!(matches!(cycle_err, Err(DomainError::Validation(_))));

        // Reparent grandchild directly under root, then detach to top-level
        let moved = db
            .update_todo(UpdateTodoInput {
                id: grandchild.id.clone(),
                parent_id: Some(Some(root.id.clone())),
                title: None,
                notes: None,
                link: None,
                links: None,
                kind: None,
                important: None,
                urgent: None,
                schedule: None,
                recurrence: None,
                remind_before_minutes: None,
            })
            .unwrap();
        assert_eq!(moved.parent_id.as_deref(), Some(root.id.as_str()));

        let detached = db
            .update_todo(UpdateTodoInput {
                id: grandchild.id.clone(),
                parent_id: Some(None),
                title: None,
                notes: None,
                link: None,
                links: None,
                kind: None,
                important: None,
                urgent: None,
                schedule: None,
                recurrence: None,
                remind_before_minutes: None,
            })
            .unwrap();
        assert_eq!(detached.parent_id, None);

        // Re-attach grandchild under child and verify cascade delete of root removes whole subtree
        db.update_todo(UpdateTodoInput {
            id: grandchild.id.clone(),
            parent_id: Some(Some(child.id.clone())),
            title: None,
            notes: None,
            link: None,
            links: None,
            kind: None,
            important: None,
            urgent: None,
            schedule: None,
            recurrence: None,
            remind_before_minutes: None,
        })
        .unwrap();

        db.delete_todo(&root.id).unwrap();
        assert!(db.list_todos(true).unwrap().is_empty());
    }

    #[test]
    fn recurring_tasks_roll_forward_and_respect_until_date() {
        use crate::domain::RecurrenceFreq;
        let db = Database::open_in_memory().unwrap();

        // 1. Weekdays recurrence on a Friday -> rolls forward to Monday
        let fri = db
            .create_todo(CreateTodoInput {
                parent_id: None,
                title: "Daily Standup".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Task,
                important: true,
                urgent: false,
                schedule: Schedule::AllDay {
                    start_date: "2026-12-25".into(), // Friday
                    end_date: "2026-12-25".into(),
                },
                recurrence: Some(RecurrenceRule {
                    freq: RecurrenceFreq::Weekdays,
                    interval: 1,
                    weekdays: vec![],
                    until_date: None,
                }),
                remind_before_minutes: None,
            })
            .unwrap();
        assert!(fri.recurrence.is_some());

        let done_fri = db.toggle_todo_complete(&fri.id, true).unwrap();
        assert!(done_fri.completed_at.is_some());
        assert!(done_fri.recurrence.is_none());

        let active = db.list_todos(false).unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].title, "Daily Standup");
        assert_eq!(
            active[0].schedule,
            Schedule::AllDay {
                start_date: "2026-12-28".into(), // Monday
                end_date: "2026-12-28".into(),
            }
        );

        // 2. Monthly recurrence on Jan 31 -> clamps to Feb 28 and respects until_date
        let jan31 = db
            .create_todo(CreateTodoInput {
                parent_id: None,
                title: "Monthly Bill".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Task,
                important: false,
                urgent: true,
                schedule: Schedule::AllDay {
                    start_date: "2027-01-31".into(),
                    end_date: "2027-01-31".into(),
                },
                recurrence: Some(RecurrenceRule {
                    freq: RecurrenceFreq::Monthly,
                    interval: 1,
                    weekdays: vec![],
                    until_date: Some("2027-02-28".into()),
                }),
                remind_before_minutes: None,
            })
            .unwrap();

        db.toggle_todo_complete(&jan31.id, true).unwrap();
        let active2 = db.list_todos(false).unwrap();
        let feb28 = active2.iter().find(|t| t.title == "Monthly Bill").unwrap();
        assert_eq!(
            feb28.schedule,
            Schedule::AllDay {
                start_date: "2027-02-28".into(),
                end_date: "2027-02-28".into(),
            }
        );

        // Completing Feb 28 exceeds until_date (2027-02-28) -> no further instance spawned
        db.toggle_todo_complete(&feb28.id, true).unwrap();
        let active3 = db.list_todos(false).unwrap();
        assert!(!active3.iter().any(|t| t.title == "Monthly Bill"));
    }

    #[test]
    fn export_and_restore_backup_roundtrip_preserves_subtasks_and_settings() {
        let db1 = Database::open_in_memory().unwrap();
        let mut settings = db1.get_settings().unwrap();
        settings.ai.base_url = "https://api.example.com/v1".into();
        settings.ai.model = "gpt-4o-mini".into();
        db1.save_settings(&settings).unwrap();

        let src = db1
            .create_source(CreateSourceInput {
                name: "Work ICS".into(),
                source_type: SourceType::Ics,
                enabled: true,
                config_json: serde_json::json!({ "url": "https://example.com/a.ics" }),
            })
            .unwrap();
        let parent = db1
            .create_todo(CreateTodoInput {
                parent_id: None,
                title: "Parent Task".into(),
                notes: "Keep me".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Task,
                important: true,
                urgent: false,
                schedule: Schedule::None,
                recurrence: None,
                remind_before_minutes: None,
            })
            .unwrap();
        let child = db1
            .create_todo(CreateTodoInput {
                parent_id: Some(parent.id.clone()),
                title: "Child Subtask".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Task,
                important: true,
                urgent: false,
                schedule: Schedule::None,
                recurrence: None,
                remind_before_minutes: None,
            })
            .unwrap();

        let json = db1.export_backup_json().unwrap();

        let db2 = Database::open_in_memory().unwrap();
        let report = db2.restore_backup_json(&json).unwrap();
        assert_eq!(report.sources_restored, 1);
        assert_eq!(report.todos_restored, 2);

        let restored_settings = db2.get_settings().unwrap();
        assert_eq!(restored_settings.ai.model, "gpt-4o-mini");
        let restored_sources = db2.list_sources().unwrap();
        assert_eq!(restored_sources[0].id, src.id);
        let restored_todos = db2.list_todos(true).unwrap();
        let restored_child = restored_todos.iter().find(|t| t.id == child.id).unwrap();
        assert_eq!(restored_child.parent_id.as_deref(), Some(parent.id.as_str()));
    }

    #[test]
    fn window_settings_etag_and_batch_reschedule_work_cleanly() {
        let db = Database::open_in_memory().unwrap();

        // Single-key window settings persistence
        let mut ws = db.get_window_settings().unwrap();
        ws.opacity = 0.78;
        ws.width = 1200;
        db.save_window_settings(&ws).unwrap();
        let loaded_ws = db.get_window_settings().unwrap();
        assert!((loaded_ws.opacity - 0.78).abs() < 1e-6);
        assert_eq!(loaded_ws.width, 1200);

        // Source ETag persistence & invalidation on config update
        let src = db
            .create_source(CreateSourceInput {
                name: "ICS".into(),
                source_type: SourceType::Ics,
                enabled: true,
                config_json: serde_json::json!({ "url": "https://example.com/1.ics" }),
            })
            .unwrap();
        assert_eq!(db.get_source_etag(&src.id).unwrap(), None);
        db.set_source_etag(&src.id, Some("\"etag-v1\"")).unwrap();
        assert_eq!(
            db.get_source_etag(&src.id).unwrap().as_deref(),
            Some("\"etag-v1\"")
        );
        db.update_source(UpdateSourceInput {
            id: src.id.clone(),
            name: None,
            enabled: None,
            config_json: Some(serde_json::json!({ "url": "https://example.com/2.ics" })),
        })
        .unwrap();
        assert_eq!(db.get_source_etag(&src.id).unwrap(), None);

        // Batch reschedule in single transaction
        let t1 = db
            .create_todo(CreateTodoInput {
                parent_id: None,
                title: "Overdue 1".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Task,
                important: false,
                urgent: false,
                schedule: Schedule::AllDay {
                    start_date: "2026-01-01".into(),
                    end_date: "2026-01-01".into(),
                },
                recurrence: None,
                remind_before_minutes: None,
            })
            .unwrap();
        let t2 = db
            .create_todo(CreateTodoInput {
                parent_id: None,
                title: "Overdue 2".into(),
                notes: "".into(),
                link: "".into(),
                links: None,
                kind: TodoKind::Task,
                important: false,
                urgent: false,
                schedule: Schedule::AllDay {
                    start_date: "2026-01-02".into(),
                    end_date: "2026-01-03".into(),
                },
                recurrence: None,
                remind_before_minutes: None,
            })
            .unwrap();

        let count = db
            .reschedule_todos(&[
                (
                    t1.id.clone(),
                    Schedule::AllDay {
                        start_date: "2026-12-25".into(),
                        end_date: "2026-12-25".into(),
                    },
                ),
                (
                    t2.id.clone(),
                    Schedule::AllDay {
                        start_date: "2026-12-25".into(),
                        end_date: "2026-12-26".into(),
                    },
                ),
            ])
            .unwrap();
        assert_eq!(count, 2);
        let todos = db.list_todos(true).unwrap();
        let updated_t2 = todos.iter().find(|t| t.id == t2.id).unwrap();
        assert_eq!(
            updated_t2.schedule,
            Schedule::AllDay {
                start_date: "2026-12-25".into(),
                end_date: "2026-12-26".into(),
            }
        );
    }
}
