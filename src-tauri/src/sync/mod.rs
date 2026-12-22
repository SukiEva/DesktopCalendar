pub mod hol;
pub mod http_pull;
pub mod ics;
pub mod outlook_local;

use std::collections::HashSet;

use async_trait::async_trait;
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::db::{default_reminder_for, schedule_to_columns, Database};
use crate::domain::{validate_todo_fields, DomainError, Schedule, SourceId, TodoKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalTodo {
    pub external_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub kind: TodoKind,
    pub schedule: Schedule,
    pub important: Option<bool>,
    pub urgent: Option<bool>,
}

#[derive(Debug)]
pub enum SyncPayload {
    FullSnapshot(Vec<ExternalTodo>),
    UpsertOnly(Vec<ExternalTodo>),
}

pub struct SyncContext {
    pub source_id: SourceId,
    pub now_utc: i64,
    pub http_client: reqwest::Client,
    pub etag: Option<String>,
}

pub struct FetchOutcome {
    pub payload: Option<SyncPayload>,
    pub next_etag: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReport {
    pub source_id: SourceId,
    pub created: usize,
    pub updated: usize,
    pub deleted: usize,
    pub synced_at: i64,
}

#[derive(Debug, Error)]
pub enum SourceError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("parse error: {0}")]
    Parse(String),
    #[error("domain error: {0}")]
    Domain(#[from] DomainError),
}

#[async_trait]
pub trait TodoSource: Send + Sync {
    fn source_type(&self) -> &'static str;
    async fn fetch(&self, ctx: &SyncContext) -> Result<FetchOutcome, SourceError>;
}

/// Core ingestion engine implementing ADR-0004 field ownership & upstream cancellation.
pub struct SyncEngine;

impl SyncEngine {
    pub async fn sync_pull_source(
        db: &Database,
        source_id: &str,
        http_client: reqwest::Client,
    ) -> Result<SyncReport, SourceError> {
        let source = db.get_source(source_id)?;
        let now = Utc::now().timestamp();
        let ctx = SyncContext {
            source_id: source.id.clone(),
            now_utc: now,
            http_client,
            etag: None,
        };

        let (outcome, default_important, default_urgent) = match source.source_type {
            crate::domain::SourceType::Ics => {
                let cfg: ics::IcsConfig = serde_json::from_value(source.config_json.clone())
                    .map_err(|e| SourceError::Parse(format!("invalid ICS config: {e}")))?;
                let (di, du) = (cfg.default_important, cfg.default_urgent);
                let provider = ics::IcsSource { config: cfg };
                (provider.fetch(&ctx).await, di, du)
            }
            crate::domain::SourceType::HttpPull => {
                let cfg: http_pull::HttpPullConfig =
                    serde_json::from_value(source.config_json.clone())
                        .map_err(|e| SourceError::Parse(format!("invalid HTTP Pull config: {e}")))?;
                let (di, du) = (cfg.default_important, cfg.default_urgent);
                let provider = http_pull::HttpPullSource { config: cfg };
                (provider.fetch(&ctx).await, di, du)
            }
            crate::domain::SourceType::OutlookLocal => {
                let cfg: outlook_local::OutlookLocalConfig =
                    serde_json::from_value(source.config_json.clone()).map_err(|e| {
                        SourceError::Parse(format!("invalid Outlook Local config: {e}"))
                    })?;
                let (di, du) = (cfg.default_important, cfg.default_urgent);
                let provider = outlook_local::OutlookLocalSource { config: cfg };
                (provider.fetch(&ctx).await, di, du)
            }
            crate::domain::SourceType::LocalPush => {
                return Err(SourceError::Parse(
                    "local_push sources are updated via HTTP push, not pulled".into(),
                ));
            }
            crate::domain::SourceType::Plugin => {
                return Err(SourceError::Parse(
                    "plugin sources must be synced via sync_plugin_source".into(),
                ));
            }
        };

        match outcome {
            Ok(fetch_outcome) => {
                let report = match fetch_outcome.payload {
                    Some(payload) => Self::apply_payload(
                        db,
                        source_id,
                        payload,
                        default_important,
                        default_urgent,
                    )?,
                    None => SyncReport {
                        source_id: source_id.to_string(),
                        created: 0,
                        updated: 0,
                        deleted: 0,
                        synced_at: now,
                    },
                };
                let _ = db.record_source_sync_status(source_id, true, None);
                Ok(report)
            }
            Err(err) => {
                let _ = db.record_source_sync_status(source_id, false, Some(&err.to_string()));
                Err(err)
            }
        }
    }

    pub fn apply_payload(
        db: &Database,
        source_id: &str,
        payload: SyncPayload,
        default_important: bool,
        default_urgent: bool,
    ) -> Result<SyncReport, DomainError> {
        let (items, is_full_snapshot) = match payload {
            SyncPayload::FullSnapshot(v) => (v, true),
            SyncPayload::UpsertOnly(v) => (v, false),
        };

        // Validate every incoming item before touching SQLite
        for item in &items {
            if item.external_id.trim().is_empty() {
                return Err(DomainError::Validation("external_id cannot be empty".into()));
            }
            validate_todo_fields(&item.title, &item.link, item.kind, &item.schedule, None)?;
        }

        let settings = db.get_settings()?;
        let now = Utc::now().timestamp();
        let mut created = 0usize;
        let mut updated = 0usize;
        let mut deleted = 0usize;

        db.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            let mut seen_external_ids = HashSet::with_capacity(items.len());

            for item in &items {
                seen_external_ids.insert(item.external_id.as_str());
                let (sk, sd, ed, sa, ea) = schedule_to_columns(&item.schedule);

                let existing: Option<(String, Option<i64>, Option<i64>, Option<i64>)> = tx
                    .query_row(
                        "SELECT id, end_at, completed_at, auto_completed_for_end_at
                         FROM todos
                         WHERE source_id = ?1 AND external_id = ?2",
                        params![source_id, item.external_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()?;

                match existing {
                    None => {
                        let id = Uuid::now_v7().to_string();
                        let important = item.important.unwrap_or(default_important);
                        let urgent = item.urgent.unwrap_or(default_urgent);
                        let remind = default_reminder_for(&settings.reminders, item.kind, &item.schedule);

                        tx.execute(
                            "INSERT INTO todos (
                                id, title, notes, link, kind, important, urgent,
                                schedule_kind, start_date, end_date, start_at, end_at,
                                remind_before_minutes, source_id, external_id,
                                created_at, updated_at
                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
                            params![
                                id,
                                item.title.trim(),
                                item.notes,
                                item.link.trim(),
                                item.kind.as_str(),
                                i64::from(important),
                                i64::from(urgent),
                                sk,
                                sd,
                                ed,
                                sa,
                                ea,
                                remind.map(i64::from),
                                source_id,
                                item.external_id,
                                now,
                                now,
                            ],
                        )?;
                        created += 1;
                    }
                    Some((todo_id, old_end_at, completed_at, auto_completed_for_end_at)) => {
                        // Upstream owns: title, kind, schedule.
                        // Local keeps: important, urgent, completed_at, remind_before_minutes, notes.
                        // Exception: if a meeting was ONLY auto-completed and is rescheduled into the future, reopen it.
                        let should_reopen = completed_at.is_some()
                            && old_end_at.is_some()
                            && auto_completed_for_end_at == old_end_at
                            && matches!(item.schedule, Schedule::Timed { end_at: Some(new_end), .. } if new_end > now);

                        let next_completed = if should_reopen { None } else { completed_at };
                        let clear_reminder = !matches!(item.schedule, Schedule::Timed { .. });

                        tx.execute(
                            "UPDATE todos
                             SET title = ?2,
                                 kind = ?3,
                                 schedule_kind = ?4,
                                 start_date = ?5,
                                 end_date = ?6,
                                 start_at = ?7,
                                 end_at = ?8,
                                 completed_at = ?9,
                                 remind_before_minutes = CASE WHEN ?10 = 1 THEN NULL ELSE remind_before_minutes END,
                                 link = CASE WHEN length(trim(?12)) > 0 THEN trim(?12) ELSE link END,
                                 updated_at = ?11
                             WHERE id = ?1",
                            params![
                                todo_id,
                                item.title.trim(),
                                item.kind.as_str(),
                                sk,
                                sd,
                                ed,
                                sa,
                                ea,
                                next_completed,
                                i64::from(clear_reminder),
                                now,
                                item.link,
                            ],
                        )?;
                        updated += 1;
                    }
                }
            }

            if is_full_snapshot {
                let mut stmt = tx.prepare(
                    "SELECT id, external_id, completed_at FROM todos WHERE source_id = ?1",
                )?;
                let existing_rows: Vec<(String, String, Option<i64>)> = stmt
                    .query_map(params![source_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<Result<Vec<_>, _>>()?;
                drop(stmt);

                for (todo_id, ext_id, completed_at) in existing_rows {
                    if !seen_external_ids.contains(ext_id.as_str()) {
                        if completed_at.is_none() {
                            tx.execute("DELETE FROM todos WHERE id = ?1", params![todo_id])?;
                            deleted += 1;
                        } else {
                            // Keep completed history, detach from upstream source
                            tx.execute(
                                "UPDATE todos SET source_id = NULL, external_id = NULL, updated_at = ?2 WHERE id = ?1",
                                params![todo_id, now],
                            )?;
                        }
                    }
                }
            }

            tx.commit()?;
            Ok(SyncReport {
                source_id: source_id.to_string(),
                created,
                updated,
                deleted,
                synced_at: now,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::UpdateTodoInput;

    #[test]
    fn sync_preserves_local_fields_and_cleans_up_cancelled_uncompleted() {
        let db = Database::open_in_memory().unwrap();
        let now = Utc::now().timestamp();
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO sources (id, name, source_type, enabled, config_json, created_at, updated_at)
                 VALUES ('src-outlook', 'Outlook ICS', 'ics', 1, '{}', ?1, ?1)",
                params![now],
            )?;
            Ok(())
        })
        .unwrap();

        let initial = vec![
            ExternalTodo {
                external_id: "evt-1".into(),
                title: "Design Review".into(),
                notes: "Initial agenda".into(),
                link: "https://meet.example.com/design".into(),
                kind: TodoKind::Meeting,
                schedule: Schedule::Timed {
                    start_at: now + 3600,
                    end_at: Some(now + 7200),
                },
                important: None,
                urgent: None,
            },
            ExternalTodo {
                external_id: "evt-2".into(),
                title: "Cancelled Meeting".into(),
                notes: "".into(),
                link: "".into(),
                kind: TodoKind::Meeting,
                schedule: Schedule::Timed {
                    start_at: now + 10800,
                    end_at: Some(now + 14400),
                },
                important: None,
                urgent: None,
            },
        ];

        let r1 = SyncEngine::apply_payload(&db, "src-outlook", SyncPayload::FullSnapshot(initial), false, false).unwrap();
        assert_eq!((r1.created, r1.updated, r1.deleted), (2, 0, 0));

        // User edits local priority & notes on evt-1
        let todos = db.list_todos(true).unwrap();
        let evt1 = todos.iter().find(|t| t.external_id.as_deref() == Some("evt-1")).unwrap();
        db.update_todo(UpdateTodoInput {
            id: evt1.id.clone(),
            parent_id: None,
            title: None,
            notes: Some("My local prep notes".into()),
            link: None,
            kind: None,
            important: Some(true),
            urgent: Some(true),
            schedule: None,
            recurrence: None,
            remind_before_minutes: Some(Some(30)),
        })
        .unwrap();

        // Upstream renames evt-1 and cancels evt-2
        let next = vec![ExternalTodo {
            external_id: "evt-1".into(),
            title: "Design Review (Moved)".into(),
            notes: "Overwrite attempt".into(),
            link: "".into(),
            kind: TodoKind::Meeting,
            schedule: Schedule::Timed {
                start_at: now + 5400,
                end_at: Some(now + 9000),
            },
            important: Some(false),
            urgent: Some(false),
        }];

        let r2 = SyncEngine::apply_payload(&db, "src-outlook", SyncPayload::FullSnapshot(next), false, false).unwrap();
        assert_eq!((r2.created, r2.updated, r2.deleted), (0, 1, 1));

        let after = db.list_todos(true).unwrap();
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].title, "Design Review (Moved)");
        assert!(after[0].important && after[0].urgent);
        assert_eq!(after[0].notes, "My local prep notes");
        assert_eq!(after[0].remind_before_minutes, Some(30));
    }
}
