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
use crate::domain::{
    merge_external_and_local_links, normalize_and_validate_links, validate_todo_fields,
    DomainError, Schedule, SourceId, SyncRule, SyncRuleField, SyncRuleKindFilter,
    SyncRuleMatchMode, SyncRuleRemindAction, TodoKind, TodoLink,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleMatchOutcome {
    pub important: Option<bool>,
    pub urgent: Option<bool>,
    pub remind_action: SyncRuleRemindAction,
}

pub fn quadrant_to_flags(quadrant: &str) -> Option<(bool, bool)> {
    match quadrant {
        "Q1" => Some((true, true)),
        "Q2" => Some((true, false)),
        "Q3" => Some((false, true)),
        "Q4" => Some((false, false)),
        _ => None,
    }
}

pub fn rules_need_body(rules: &[SyncRule], source_id: &str) -> bool {
    rules.iter().any(|rule| {
        if !rule.enabled || rule.pattern.trim().is_empty() {
            return false;
        }
        if let Some(ref target) = rule.source_id {
            if !target.is_empty() && target != source_id {
                return false;
            }
        }
        matches!(rule.match_field, SyncRuleField::Notes | SyncRuleField::Any)
    })
}

enum CompiledRuleMatcher {
    Contains(Vec<String>),
    Regex(regex::Regex),
}

pub struct CompiledSyncRule {
    source_id: Option<String>,
    kind_filter: SyncRuleKindFilter,
    match_field: SyncRuleField,
    matcher: CompiledRuleMatcher,
    outcome: RuleMatchOutcome,
}

pub fn compile_sync_rules(rules: &[SyncRule]) -> Vec<CompiledSyncRule> {
    let mut compiled = Vec::new();
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let pattern = rule.pattern.trim();
        if pattern.is_empty() {
            continue;
        }
        let matcher = match rule.match_mode {
            SyncRuleMatchMode::Contains => {
                let keywords: Vec<String> = pattern
                    .split([',', '，', ';', '；', '|', '\n'])
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                if keywords.is_empty() {
                    continue;
                }
                CompiledRuleMatcher::Contains(keywords)
            }
            SyncRuleMatchMode::Regex => {
                match regex::RegexBuilder::new(pattern)
                    .case_insensitive(true)
                    .build()
                {
                    Ok(re) => CompiledRuleMatcher::Regex(re),
                    Err(_) => continue,
                }
            }
        };
        let (important, urgent) = rule
            .quadrant
            .as_deref()
            .and_then(quadrant_to_flags)
            .map(|(imp, urg)| (Some(imp), Some(urg)))
            .unwrap_or((None, None));
        let source_id = rule
            .source_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        compiled.push(CompiledSyncRule {
            source_id,
            kind_filter: rule.kind_filter,
            match_field: rule.match_field,
            matcher,
            outcome: RuleMatchOutcome {
                important,
                urgent,
                remind_action: rule.remind_action,
            },
        });
    }
    compiled
}

pub fn match_compiled_sync_rules(
    rules: &[CompiledSyncRule],
    source_id: &str,
    kind: TodoKind,
    title: &str,
    notes: &str,
    link: &str,
    body: &str,
) -> Option<RuleMatchOutcome> {
    for rule in rules {
        if let Some(ref target_source) = rule.source_id {
            if target_source != source_id {
                continue;
            }
        }
        let kind_ok = match rule.kind_filter {
            SyncRuleKindFilter::All => true,
            SyncRuleKindFilter::Meeting => kind == TodoKind::Meeting,
            SyncRuleKindFilter::Task => kind == TodoKind::Task,
        };
        if !kind_ok {
            continue;
        }

        let haystacks: [&str; 4] = match rule.match_field {
            SyncRuleField::Title => [title, "", "", ""],
            SyncRuleField::Notes => [notes, body, "", ""],
            SyncRuleField::Link => [link, "", "", ""],
            SyncRuleField::Any => [title, notes, link, body],
        };

        let matched = match &rule.matcher {
            CompiledRuleMatcher::Contains(keywords) => haystacks.iter().any(|h| {
                if h.is_empty() {
                    return false;
                }
                let lower = h.to_lowercase();
                keywords.iter().any(|kw| lower.contains(kw))
            }),
            CompiledRuleMatcher::Regex(re) => {
                haystacks.iter().any(|h| !h.is_empty() && re.is_match(h))
            }
        };

        if matched {
            return Some(rule.outcome);
        }
    }
    None
}

pub fn match_sync_rules(
    rules: &[SyncRule],
    source_id: &str,
    kind: TodoKind,
    title: &str,
    notes: &str,
    link: &str,
    body: &str,
) -> Option<RuleMatchOutcome> {
    let compiled = compile_sync_rules(rules);
    match_compiled_sync_rules(&compiled, source_id, kind, title, notes, link, body)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplySyncRulesReport {
    pub matched: usize,
    pub updated: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalTodo {
    pub external_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    /// Optional extra body text (e.g. Outlook appointment Body) used only for sync rule
    /// matching on initial creation, without polluting the persisted `notes` field.
    #[serde(default, skip_serializing)]
    pub match_body: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub links: Vec<TodoLink>,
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
    pub include_body: bool,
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
        let saved_etag = db.get_source_etag(source_id).ok().flatten();
        let include_body = db
            .get_settings()
            .map(|s| rules_need_body(&s.sync_rules, &source.id))
            .unwrap_or(false);
        let now = Utc::now().timestamp();
        let ctx = SyncContext {
            source_id: source.id.clone(),
            now_utc: now,
            http_client,
            etag: saved_etag.clone(),
            include_body,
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
                if fetch_outcome.next_etag != saved_etag {
                    let _ = db.set_source_etag(source_id, fetch_outcome.next_etag.as_deref());
                }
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
            let (primary_link, _) = normalize_and_validate_links(
                &item.link,
                if item.links.is_empty() {
                    None
                } else {
                    Some(&item.links)
                },
            )?;
            validate_todo_fields(&item.title, &primary_link, item.kind, &item.schedule, None)?;
        }

        let settings = db.get_settings()?;
        let compiled_rules = compile_sync_rules(&settings.sync_rules);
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

                let (incoming_primary_link, incoming_links) = normalize_and_validate_links(
                    &item.link,
                    if item.links.is_empty() {
                        None
                    } else {
                        Some(&item.links)
                    },
                )?;
                let incoming_links_haystack = incoming_links
                    .iter()
                    .map(|l| {
                        if l.label.is_empty() {
                            l.url.clone()
                        } else {
                            format!("{} {}", l.label, l.url)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");

                #[allow(clippy::type_complexity)]
                let existing: Option<(
                    String,
                    String,
                    String,
                    String,
                    Option<String>,
                    Option<String>,
                    Option<i64>,
                    Option<i64>,
                    Option<i64>,
                    Option<i64>,
                    Option<i64>,
                    String,
                    Option<String>,
                )> = tx
                    .query_row(
                        "SELECT id, title, kind, schedule_kind, start_date, end_date,
                                start_at, end_at, completed_at, auto_completed_for_end_at,
                                remind_before_minutes, link, links_json
                         FROM todos
                         WHERE source_id = ?1 AND external_id = ?2",
                        params![source_id, item.external_id],
                        |r| {
                            Ok((
                                r.get(0)?,
                                r.get(1)?,
                                r.get(2)?,
                                r.get(3)?,
                                r.get(4)?,
                                r.get(5)?,
                                r.get(6)?,
                                r.get(7)?,
                                r.get(8)?,
                                r.get(9)?,
                                r.get(10)?,
                                r.get(11)?,
                                r.get(12)?,
                            ))
                        },
                    )
                    .optional()?;

                match existing {
                    None => {
                        let id = Uuid::now_v7().to_string();
                        let rule_hit = match_compiled_sync_rules(
                            &compiled_rules,
                            source_id,
                            item.kind,
                            item.title.trim(),
                            &item.notes,
                            &incoming_links_haystack,
                            &item.match_body,
                        );
                        let mut important = item.important.unwrap_or(default_important);
                        let mut urgent = item.urgent.unwrap_or(default_urgent);
                        let mut remind =
                            default_reminder_for(&settings.reminders, item.kind, &item.schedule);
                        if let Some(hit) = rule_hit {
                            if let Some(imp) = hit.important {
                                important = imp;
                            }
                            if let Some(urg) = hit.urgent {
                                urgent = urg;
                            }
                            if matches!(item.schedule, Schedule::Timed { .. }) {
                                match hit.remind_action {
                                    SyncRuleRemindAction::Default => {}
                                    SyncRuleRemindAction::None => remind = None,
                                    SyncRuleRemindAction::Minutes { minutes } => {
                                        remind = Some(minutes);
                                    }
                                }
                            }
                        }

                        let links_json = serde_json::to_string(&incoming_links)?;
                        tx.execute(
                            "INSERT INTO todos (
                                id, title, notes, link, links_json, kind, important, urgent,
                                schedule_kind, start_date, end_date, start_at, end_at,
                                remind_before_minutes, source_id, external_id,
                                created_at, updated_at
                             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                            params![
                                id,
                                item.title.trim(),
                                item.notes,
                                incoming_primary_link,
                                links_json,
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
                    Some((
                        todo_id,
                        old_title,
                        old_kind,
                        old_sk,
                        old_sd,
                        old_ed,
                        old_sa,
                        old_ea,
                        completed_at,
                        auto_completed_for_end_at,
                        old_remind,
                        old_link,
                        old_links_raw,
                    )) => {
                        let should_reopen = completed_at.is_some()
                            && old_ea.is_some()
                            && auto_completed_for_end_at == old_ea
                            && matches!(item.schedule, Schedule::Timed { end_at: Some(new_end), .. } if new_end > now);

                        let next_completed = if should_reopen { None } else { completed_at };
                        let clear_reminder = !matches!(item.schedule, Schedule::Timed { .. });
                        let next_remind = if clear_reminder { None } else { old_remind };
                        let incoming_title = item.title.trim();

                        let mut old_links: Vec<TodoLink> = old_links_raw
                            .as_deref()
                            .and_then(|s| serde_json::from_str::<Vec<TodoLink>>(s).ok())
                            .unwrap_or_default();
                        if old_links.is_empty() && !old_link.trim().is_empty() {
                            old_links.push(TodoLink {
                                label: String::new(),
                                url: old_link.trim().to_string(),
                                is_primary: true,
                            });
                        }
                        let (next_link, next_links) = merge_external_and_local_links(
                            &old_links,
                            &old_link,
                            &incoming_links,
                        );
                        let next_links_json = serde_json::to_string(&next_links)?;

                        let unchanged = old_title == incoming_title
                            && old_kind == item.kind.as_str()
                            && old_sk == sk
                            && old_sd.as_deref() == sd
                            && old_ed.as_deref() == ed
                            && old_sa == sa
                            && old_ea == ea
                            && completed_at == next_completed
                            && old_remind == next_remind
                            && old_link == next_link
                            && old_links == next_links;

                        if unchanged {
                            continue;
                        }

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
                                 remind_before_minutes = ?10,
                                 link = ?11,
                                 links_json = ?12,
                                 updated_at = ?13
                             WHERE id = ?1",
                            params![
                                todo_id,
                                incoming_title,
                                item.kind.as_str(),
                                sk,
                                sd,
                                ed,
                                sa,
                                ea,
                                next_completed,
                                next_remind,
                                next_link,
                                next_links_json,
                                now,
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

    /// Re-evaluates all enabled `sync_rules` against existing uncompleted external todos.
    pub fn apply_rules_to_existing(db: &Database) -> Result<ApplySyncRulesReport, DomainError> {
        let settings = db.get_settings()?;
        let compiled_rules = compile_sync_rules(&settings.sync_rules);
        let now = Utc::now().timestamp();
        let mut matched = 0usize;
        let mut updated = 0usize;

        db.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            let mut stmt = tx.prepare(
                "SELECT id, source_id, kind, title, notes, link, links_json, schedule_kind,
                        important, urgent, remind_before_minutes
                 FROM todos
                 WHERE source_id IS NOT NULL AND completed_at IS NULL",
            )?;
            #[allow(clippy::type_complexity)]
            let rows: Vec<(
                String,
                String,
                String,
                String,
                String,
                String,
                Option<String>,
                String,
                i64,
                i64,
                Option<i64>,
            )> = stmt
                .query_map([], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                        r.get(10)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            for (
                id,
                source_id,
                kind_str,
                title,
                notes,
                link,
                links_raw,
                schedule_kind,
                old_imp,
                old_urg,
                old_remind,
            ) in rows
            {
                let kind = if kind_str == "meeting" {
                    TodoKind::Meeting
                } else {
                    TodoKind::Task
                };
                let parsed_links: Vec<TodoLink> = links_raw
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<Vec<TodoLink>>(s).ok())
                    .unwrap_or_default();
                let links_haystack = if parsed_links.is_empty() {
                    link
                } else {
                    parsed_links
                        .iter()
                        .map(|l| {
                            if l.label.is_empty() {
                                l.url.clone()
                            } else {
                                format!("{} {}", l.label, l.url)
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                let Some(hit) = match_compiled_sync_rules(
                    &compiled_rules,
                    &source_id,
                    kind,
                    &title,
                    &notes,
                    &links_haystack,
                    "",
                ) else {
                    continue;
                };
                matched += 1;

                let next_imp = hit.important.map(i64::from).unwrap_or(old_imp);
                let next_urg = hit.urgent.map(i64::from).unwrap_or(old_urg);
                let next_remind = if schedule_kind == "timed" {
                    match hit.remind_action {
                        SyncRuleRemindAction::Default => old_remind,
                        SyncRuleRemindAction::None => None,
                        SyncRuleRemindAction::Minutes { minutes } => Some(i64::from(minutes)),
                    }
                } else {
                    old_remind
                };

                if next_imp != old_imp || next_urg != old_urg || next_remind != old_remind {
                    let remind_changed = next_remind != old_remind;
                    tx.execute(
                        "UPDATE todos
                         SET important = ?2,
                             urgent = ?3,
                             remind_before_minutes = ?4,
                             reminded_for_start_at = CASE WHEN ?5 = 1 THEN NULL ELSE reminded_for_start_at END,
                             updated_at = ?6
                         WHERE id = ?1",
                        params![
                            id,
                            next_imp,
                            next_urg,
                            next_remind,
                            i64::from(remind_changed),
                            now,
                        ],
                    )?;
                    updated += 1;
                }
            }

            tx.commit()?;
            Ok(ApplySyncRulesReport { matched, updated })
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
                match_body: String::new(),
                link: "https://meet.example.com/design".into(),
                links: Vec::new(),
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
                match_body: String::new(),
                link: "".into(),
                links: Vec::new(),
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
            links: None,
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
            match_body: String::new(),
            link: "".into(),
            links: Vec::new(),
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

    #[test]
    fn sync_rules_assign_priority_and_reminder_on_create_and_apply_to_existing() {
        let db = Database::open_in_memory().unwrap();
        let now = Utc::now().timestamp();
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO sources (id, name, source_type, enabled, config_json, created_at, updated_at)
                 VALUES ('src-outlook', 'Outlook', 'outlook_local', 1, '{}', ?1, ?1)",
                params![now],
            )?;
            Ok(())
        })
        .unwrap();

        let mut settings = db.get_settings().unwrap();
        settings.sync_rules = vec![
            SyncRule {
                id: "r1".into(),
                name: "Review P1".into(),
                enabled: true,
                source_id: None,
                kind_filter: SyncRuleKindFilter::Meeting,
                match_field: SyncRuleField::Title,
                match_mode: SyncRuleMatchMode::Contains,
                pattern: "评审, 1on1".into(),
                quadrant: Some("Q1".into()),
                remind_action: SyncRuleRemindAction::Minutes { minutes: 15 },
            },
            SyncRule {
                id: "r2".into(),
                name: "FYI Mute".into(),
                enabled: true,
                source_id: Some("src-outlook".into()),
                kind_filter: SyncRuleKindFilter::All,
                match_field: SyncRuleField::Title,
                match_mode: SyncRuleMatchMode::Regex,
                pattern: r"^\[?FYI\]?".into(),
                quadrant: Some("Q4".into()),
                remind_action: SyncRuleRemindAction::None,
            },
        ];
        db.save_settings(&settings).unwrap();

        let incoming = vec![
            ExternalTodo {
                external_id: "m1".into(),
                title: "架构评审会".into(),
                notes: "".into(),
                match_body: String::new(),
                link: "".into(),
                links: Vec::new(),
                kind: TodoKind::Meeting,
                schedule: Schedule::Timed {
                    start_at: now + 7200,
                    end_at: Some(now + 10800),
                },
                important: None,
                urgent: None,
            },
            ExternalTodo {
                external_id: "m2".into(),
                title: "[FYI] 公司分享".into(),
                notes: "".into(),
                match_body: String::new(),
                link: "".into(),
                links: Vec::new(),
                kind: TodoKind::Meeting,
                schedule: Schedule::Timed {
                    start_at: now + 14400,
                    end_at: Some(now + 18000),
                },
                important: None,
                urgent: None,
            },
            ExternalTodo {
                external_id: "m3".into(),
                title: "普通周会".into(),
                notes: "".into(),
                match_body: String::new(),
                link: "".into(),
                links: Vec::new(),
                kind: TodoKind::Meeting,
                schedule: Schedule::Timed {
                    start_at: now + 21600,
                    end_at: Some(now + 25200),
                },
                important: None,
                urgent: None,
            },
        ];

        SyncEngine::apply_payload(
            &db,
            "src-outlook",
            SyncPayload::FullSnapshot(incoming),
            false,
            false,
        )
        .unwrap();

        let todos = db.list_todos(true).unwrap();
        let m1 = todos.iter().find(|t| t.external_id.as_deref() == Some("m1")).unwrap();
        assert!(m1.important && m1.urgent);
        assert_eq!(m1.remind_before_minutes, Some(15));

        let m2 = todos.iter().find(|t| t.external_id.as_deref() == Some("m2")).unwrap();
        assert!(!m2.important && !m2.urgent);
        assert_eq!(m2.remind_before_minutes, None);

        let m3 = todos.iter().find(|t| t.external_id.as_deref() == Some("m3")).unwrap();
        assert!(!m3.important && !m3.urgent);
        assert_eq!(m3.remind_before_minutes, Some(10));

        // Add a new rule for "周会" and apply to existing uncompleted todos
        settings.sync_rules.push(SyncRule {
            id: "r3".into(),
            name: "Weekly Q2".into(),
            enabled: true,
            source_id: None,
            kind_filter: SyncRuleKindFilter::Meeting,
            match_field: SyncRuleField::Title,
            match_mode: SyncRuleMatchMode::Contains,
            pattern: "周会".into(),
            quadrant: Some("Q2".into()),
            remind_action: SyncRuleRemindAction::Minutes { minutes: 5 },
        });
        db.save_settings(&settings).unwrap();

        let report = SyncEngine::apply_rules_to_existing(&db).unwrap();
        assert_eq!(report.matched, 3);
        assert_eq!(report.updated, 1);

        let after = db.list_todos(true).unwrap();
        let m3_after = after.iter().find(|t| t.external_id.as_deref() == Some("m3")).unwrap();
        assert!(m3_after.important && !m3_after.urgent);
        assert_eq!(m3_after.remind_before_minutes, Some(5));
    }

    #[test]
    fn sync_rules_match_transient_body_without_polluting_notes() {
        let db = Database::open_in_memory().unwrap();
        let now = Utc::now().timestamp();
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO sources (id, name, source_type, enabled, config_json, created_at, updated_at)
                 VALUES ('src-outlook', 'Outlook', 'outlook_local', 1, '{}', ?1, ?1)",
                params![now],
            )?;
            Ok(())
        })
        .unwrap();

        let mut settings = db.get_settings().unwrap();
        settings.sync_rules = vec![SyncRule {
            id: "r-body".into(),
            name: "Project Alpha Body".into(),
            enabled: true,
            source_id: Some("src-outlook".into()),
            kind_filter: SyncRuleKindFilter::Meeting,
            match_field: SyncRuleField::Notes,
            match_mode: SyncRuleMatchMode::Contains,
            pattern: "Project Alpha".into(),
            quadrant: Some("Q1".into()),
            remind_action: SyncRuleRemindAction::Minutes { minutes: 15 },
        }];
        db.save_settings(&settings).unwrap();

        assert!(rules_need_body(&settings.sync_rules, "src-outlook"));
        assert!(!rules_need_body(&settings.sync_rules, "src-other"));

        let incoming = vec![ExternalTodo {
            external_id: "body-1".into(),
            title: "常规沟通".into(),
            notes: "Room 302".into(),
            match_body: "议题：讨论 Project Alpha 上线风险\nTeams 链接...".into(),
            link: "".into(),
            links: Vec::new(),
            kind: TodoKind::Meeting,
            schedule: Schedule::Timed {
                start_at: now + 3600,
                end_at: Some(now + 7200),
            },
            important: None,
            urgent: None,
        }];

        SyncEngine::apply_payload(
            &db,
            "src-outlook",
            SyncPayload::FullSnapshot(incoming),
            false,
            false,
        )
        .unwrap();

        let todos = db.list_todos(true).unwrap();
        assert_eq!(todos.len(), 1);
        assert!(todos[0].important && todos[0].urgent);
        assert_eq!(todos[0].remind_before_minutes, Some(15));
        // Persisted notes stays clean (only Location, never polluted by Outlook body)
        assert_eq!(todos[0].notes, "Room 302");
    }

    #[test]
    fn sync_skips_unchanged_external_items_without_counting_updates() {
        let db = Database::open_in_memory().unwrap();
        let now = Utc::now().timestamp();
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO sources (id, name, source_type, enabled, config_json, created_at, updated_at)
                 VALUES ('src-ics', 'ICS', 'ics', 1, '{}', ?1, ?1)",
                params![now],
            )?;
            Ok(())
        })
        .unwrap();

        let items = vec![ExternalTodo {
            external_id: "stable-1".into(),
            title: "Weekly Standup".into(),
            notes: "".into(),
            match_body: String::new(),
            link: "https://meet.example.com/standup".into(),
            links: Vec::new(),
            kind: TodoKind::Meeting,
            schedule: Schedule::Timed {
                start_at: now + 3600,
                end_at: Some(now + 5400),
            },
            important: None,
            urgent: None,
        }];

        let r1 = SyncEngine::apply_payload(
            &db,
            "src-ics",
            SyncPayload::FullSnapshot(items.clone()),
            false,
            false,
        )
        .unwrap();
        assert_eq!((r1.created, r1.updated, r1.deleted), (1, 0, 0));

        // Second identical sync should be a complete no-op (updated == 0)
        let r2 = SyncEngine::apply_payload(
            &db,
            "src-ics",
            SyncPayload::FullSnapshot(items),
            false,
            false,
        )
        .unwrap();
        assert_eq!((r2.created, r2.updated, r2.deleted), (0, 0, 0));
    }

    #[test]
    fn unidirectional_sync_preserves_local_extra_links() {
        let db = Database::open_in_memory().unwrap();
        let src = db
            .create_source(crate::domain::CreateSourceInput {
                name: "Calendar".into(),
                source_type: crate::domain::SourceType::Ics,
                enabled: true,
                config_json: serde_json::json!({}),
            })
            .unwrap();
        let now = Utc::now().timestamp();
        let first = vec![ExternalTodo {
            external_id: "evt-multi-link".into(),
            title: "Design Sync".into(),
            notes: "".into(),
            match_body: "".into(),
            link: "https://meet.example.com/v1".into(),
            links: vec![TodoLink {
                label: "会议".into(),
                url: "https://meet.example.com/v1".into(),
                is_primary: true,
            }],
            kind: TodoKind::Meeting,
            schedule: Schedule::Timed {
                start_at: now + 3600,
                end_at: Some(now + 5400),
            },
            important: None,
            urgent: None,
        }];
        SyncEngine::apply_payload(&db, &src.id, SyncPayload::FullSnapshot(first), false, false)
            .unwrap();

        // User adds a local PRD link in DesktopCalendar
        let todo = db.list_todos(true).unwrap().pop().unwrap();
        db.update_todo(UpdateTodoInput {
            id: todo.id.clone(),
            parent_id: None,
            title: None,
            notes: None,
            link: None,
            links: Some(vec![
                TodoLink {
                    label: "会议".into(),
                    url: "https://meet.example.com/v1".into(),
                    is_primary: false,
                },
                TodoLink {
                    label: "PRD".into(),
                    url: "https://docs.example.com/prd".into(),
                    is_primary: true,
                },
            ]),
            kind: None,
            important: None,
            urgent: None,
            schedule: None,
            recurrence: None,
            remind_before_minutes: None,
        })
        .unwrap();

        // Upstream updates meeting link to v2
        let second = vec![ExternalTodo {
            external_id: "evt-multi-link".into(),
            title: "Design Sync".into(),
            notes: "".into(),
            match_body: "".into(),
            link: "https://meet.example.com/v2".into(),
            links: vec![TodoLink {
                label: "会议".into(),
                url: "https://meet.example.com/v2".into(),
                is_primary: true,
            }],
            kind: TodoKind::Meeting,
            schedule: Schedule::Timed {
                start_at: now + 3600,
                end_at: Some(now + 5400),
            },
            important: None,
            urgent: None,
        }];
        let r = SyncEngine::apply_payload(
            &db,
            &src.id,
            SyncPayload::FullSnapshot(second),
            false,
            false,
        )
        .unwrap();
        assert_eq!(r.updated, 1);

        // User explicitly set PRD as primary, so primary link stays PRD even after upstream updated v1 -> v2
        let after = db.list_todos(true).unwrap().pop().unwrap();
        assert_eq!(after.link, "https://docs.example.com/prd");
        assert!(after.links.iter().any(|l| l.url == "https://meet.example.com/v2" && !l.is_primary));
        let prd = after
            .links
            .iter()
            .find(|l| l.url == "https://docs.example.com/prd")
            .expect("local PRD link should be preserved");
        assert_eq!(prd.label, "PRD");
        assert!(prd.is_primary);
    }
}
