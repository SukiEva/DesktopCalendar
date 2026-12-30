use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub type TodoId = String;
pub type SourceId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoKind {
    Task,
    Meeting,
}

impl Default for TodoKind {
    fn default() -> Self {
        Self::Task
    }
}

impl TodoKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Meeting => "meeting",
        }
    }

    pub fn from_db(s: &str) -> Result<Self, DomainError> {
        match s {
            "task" => Ok(Self::Task),
            "meeting" => Ok(Self::Meeting),
            other => Err(DomainError::Validation(format!("invalid todo kind: {other}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quadrant {
    Q1,
    Q2,
    Q3,
    Q4,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Schedule {
    None,
    AllDay {
        start_date: String,
        end_date: String,
    },
    Timed {
        start_at: i64,
        end_at: Option<i64>,
    },
}

impl Default for Schedule {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceFreq {
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    Yearly,
}

fn default_recurrence_interval() -> u16 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurrenceRule {
    pub freq: RecurrenceFreq,
    #[serde(default = "default_recurrence_interval")]
    pub interval: u16,
    /// ISO weekdays 1=Mon .. 7=Sun (used when freq == Weekly; empty = anchor weekday)
    #[serde(default)]
    pub weekdays: Vec<u8>,
    /// Optional inclusive end date (YYYY-MM-DD)
    #[serde(default)]
    pub until_date: Option<String>,
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoLink {
    #[serde(default)]
    pub label: String,
    pub url: String,
    #[serde(default)]
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Todo {
    pub id: TodoId,
    #[serde(default)]
    pub parent_id: Option<TodoId>,
    pub title: String,
    pub notes: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub links: Vec<TodoLink>,
    pub kind: TodoKind,
    pub important: bool,
    pub urgent: bool,
    pub schedule: Schedule,
    #[serde(default)]
    pub recurrence: Option<RecurrenceRule>,
    pub remind_before_minutes: Option<u16>,
    pub completed_at: Option<i64>,
    pub source_id: Option<SourceId>,
    pub external_id: Option<String>,
    #[serde(default)]
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Todo {
    pub fn quadrant(&self) -> Quadrant {
        match (self.important, self.urgent) {
            (true, true) => Quadrant::Q1,
            (true, false) => Quadrant::Q2,
            (false, true) => Quadrant::Q3,
            (false, false) => Quadrant::Q4,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateTodoInput {
    #[serde(default)]
    pub parent_id: Option<TodoId>,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub links: Option<Vec<TodoLink>>,
    #[serde(default)]
    pub kind: TodoKind,
    #[serde(default)]
    pub important: bool,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default)]
    pub schedule: Schedule,
    #[serde(default)]
    pub recurrence: Option<RecurrenceRule>,
    /// None = apply default reminder for `kind`; Some(None) = explicitly no reminder
    #[serde(default)]
    pub remind_before_minutes: Option<Option<u16>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateTodoInput {
    pub id: TodoId,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub parent_id: Option<Option<TodoId>>,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub link: Option<String>,
    pub links: Option<Vec<TodoLink>>,
    pub kind: Option<TodoKind>,
    pub important: Option<bool>,
    pub urgent: Option<bool>,
    pub schedule: Option<Schedule>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub recurrence: Option<Option<RecurrenceRule>>,
    pub remind_before_minutes: Option<Option<u16>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    Desktop,
    Floating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Ics,
    HttpPull,
    LocalPush,
    OutlookLocal,
    Plugin,
}

impl SourceType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ics => "ics",
            Self::HttpPull => "http_pull",
            Self::LocalPush => "local_push",
            Self::OutlookLocal => "outlook_local",
            Self::Plugin => "plugin",
        }
    }

    pub fn from_db(s: &str) -> Result<Self, DomainError> {
        match s {
            "ics" => Ok(Self::Ics),
            "http_pull" => Ok(Self::HttpPull),
            "local_push" => Ok(Self::LocalPush),
            "outlook_local" => Ok(Self::OutlookLocal),
            "plugin" => Ok(Self::Plugin),
            other => Err(DomainError::Validation(format!("invalid source_type: {other}"))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceView {
    pub id: SourceId,
    pub name: String,
    pub source_type: SourceType,
    pub enabled: bool,
    pub config_json: serde_json::Value,
    pub last_sync_at: Option<i64>,
    pub last_sync_status: Option<String>,
    pub last_sync_error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateSourceInput {
    pub name: String,
    pub source_type: SourceType,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub config_json: serde_json::Value,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateSourceInput {
    pub id: SourceId,
    pub name: Option<String>,
    pub enabled: Option<bool>,
    pub config_json: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowSettings {
    pub mode: WindowMode,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub desktop_x: Option<i32>,
    #[serde(default)]
    pub desktop_y: Option<i32>,
    #[serde(default)]
    pub desktop_width: Option<u32>,
    #[serde(default)]
    pub desktop_height: Option<u32>,
    pub opacity: f64,
    pub locked: bool,
    pub split_ratio: f64,
    pub left_collapsed: bool,
    pub right_collapsed: bool,
    pub left_tab: String,
    pub calendar_view: String,
    #[serde(default = "default_theme_mode")]
    pub theme_mode: String,
    #[serde(default = "default_light_theme")]
    pub light_theme: String,
    #[serde(default = "default_dark_theme")]
    pub dark_theme: String,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_font_size")]
    pub font_size: u8,
}

fn default_theme_mode() -> String {
    "light".to_string()
}

fn default_light_theme() -> String {
    "claude-light".to_string()
}

fn default_dark_theme() -> String {
    "claude-dark".to_string()
}

fn default_locale() -> String {
    "zh-CN".to_string()
}

fn default_font_family() -> String {
    "system".to_string()
}

fn default_font_size() -> u8 {
    16
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            mode: WindowMode::Desktop,
            x: None,
            y: None,
            width: 1040,
            height: 680,
            desktop_x: None,
            desktop_y: None,
            desktop_width: None,
            desktop_height: None,
            opacity: 0.94,
            locked: false,
            split_ratio: 0.46,
            left_collapsed: false,
            right_collapsed: false,
            left_tab: "quadrant".to_string(),
            calendar_view: "month".to_string(),
            theme_mode: default_theme_mode(),
            light_theme: default_light_theme(),
            dark_theme: default_dark_theme(),
            locale: default_locale(),
            font_family: default_font_family(),
            font_size: default_font_size(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReminderSettings {
    pub default_meeting_minutes: Option<u16>,
    pub default_task_minutes: Option<u16>,
}

impl Default for ReminderSettings {
    fn default() -> Self {
        Self {
            default_meeting_minutes: Some(10),
            default_task_minutes: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralSettings {
    pub autostart: bool,
    pub global_shortcut: String,
    #[serde(default)]
    pub start_minimized_to_tray: bool,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            autostart: false,
            global_shortcut: "CmdOrCtrl+Shift+D".to_string(),
            start_minimized_to_tray: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalPushSettings {
    pub enabled: bool,
    pub port: u16,
    pub token: String,
}

impl Default for LocalPushSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 17890,
            token: uuid::Uuid::now_v7().simple().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    System,
    Custom,
    Direct,
}

impl Default for ProxyMode {
    fn default() -> Self {
        Self::System
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyScopes {
    #[serde(default = "default_true")]
    pub updates: bool,
    #[serde(default = "default_true")]
    pub feeds: bool,
    #[serde(default = "default_true")]
    pub plugins: bool,
    #[serde(default = "default_true")]
    pub ai: bool,
}

impl Default for ProxyScopes {
    fn default() -> Self {
        Self {
            updates: true,
            feeds: true,
            plugins: true,
            ai: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxySettings {
    #[serde(default)]
    pub mode: ProxyMode,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub scopes: ProxyScopes,
}

impl Default for ProxySettings {
    fn default() -> Self {
        Self {
            mode: ProxyMode::System,
            url: String::new(),
            scopes: ProxyScopes::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncRuleField {
    #[default]
    Title,
    Notes,
    Link,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncRuleMatchMode {
    #[default]
    Contains,
    Regex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncRuleKindFilter {
    #[default]
    All,
    Meeting,
    Task,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum SyncRuleRemindAction {
    #[default]
    Default,
    None,
    Minutes { minutes: u16 },
}

fn default_sync_rule_enabled() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRule {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_sync_rule_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub source_id: Option<String>,
    #[serde(default)]
    pub kind_filter: SyncRuleKindFilter,
    #[serde(default)]
    pub match_field: SyncRuleField,
    #[serde(default)]
    pub match_mode: SyncRuleMatchMode,
    #[serde(default)]
    pub pattern: String,
    #[serde(default)]
    pub quadrant: Option<String>,
    #[serde(default)]
    pub remind_action: SyncRuleRemindAction,
}

pub fn validate_sync_rules(rules: &[SyncRule]) -> Result<(), DomainError> {
    for rule in rules {
        if let Some(ref q) = rule.quadrant {
            if !matches!(q.as_str(), "Q1" | "Q2" | "Q3" | "Q4") {
                return Err(DomainError::Validation(format!(
                    "invalid sync rule quadrant: {q}"
                )));
            }
        }
        if rule.match_mode == SyncRuleMatchMode::Regex {
            let trimmed = rule.pattern.trim();
            if !trimmed.is_empty() {
                regex::RegexBuilder::new(trimmed)
                    .case_insensitive(true)
                    .build()
                    .map_err(|e| {
                        DomainError::Validation(format!("Invalid sync rule regex: {e}"))
                    })?;
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiSettings {
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub report_prompt: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppSettings {
    pub window: WindowSettings,
    pub reminders: ReminderSettings,
    pub general: GeneralSettings,
    pub local_push: LocalPushSettings,
    #[serde(default)]
    pub proxy: ProxySettings,
    #[serde(default)]
    pub sync_rules: Vec<SyncRule>,
    #[serde(default)]
    pub ai: AiSettings,
}

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        let code = match &err {
            DomainError::Validation(_) => "VALIDATION_ERROR",
            DomainError::NotFound(_) => "NOT_FOUND",
            DomainError::Database(_) => "DB_ERROR",
            DomainError::Serde(_) => "SERIALIZATION_ERROR",
        };
        Self {
            code: code.to_string(),
            message: err.to_string(),
        }
    }
}

const ALLOWED_REMIND_MINUTES: [u16; 6] = [0, 5, 10, 15, 30, 60];

pub fn validate_external_url(raw: &str) -> Result<(), DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Ok(())
    } else {
        Err(DomainError::Validation(
            "link must start with http:// or https://".into(),
        ))
    }
}

pub fn normalize_and_validate_links(
    primary_link: &str,
    links: Option<&[TodoLink]>,
) -> Result<(String, Vec<TodoLink>), DomainError> {
    let mut cleaned: Vec<TodoLink> = Vec::new();
    match links {
        Some(items) => {
            for item in items {
                let url = item.url.trim();
                if url.is_empty() {
                    continue;
                }
                validate_external_url(url)?;
                let label = item.label.trim().to_string();
                if let Some(existing) = cleaned.iter_mut().find(|l| l.url == url) {
                    if existing.label.is_empty() && !label.is_empty() {
                        existing.label = label;
                    }
                    if item.is_primary {
                        existing.is_primary = true;
                    }
                } else {
                    cleaned.push(TodoLink {
                        label,
                        url: url.to_string(),
                        is_primary: item.is_primary,
                    });
                }
            }
        }
        None => {
            let trimmed = primary_link.trim();
            if !trimmed.is_empty() {
                validate_external_url(trimmed)?;
                cleaned.push(TodoLink {
                    label: String::new(),
                    url: trimmed.to_string(),
                    is_primary: true,
                });
            }
        }
    }

    // Ensure at most one link is marked is_primary; default to the first link if none marked
    let primary_idx = cleaned.iter().position(|l| l.is_primary).unwrap_or(0);
    for (idx, item) in cleaned.iter_mut().enumerate() {
        item.is_primary = idx == primary_idx;
    }

    let primary = cleaned
        .get(primary_idx)
        .map(|l| l.url.clone())
        .unwrap_or_default();
    Ok((primary, cleaned))
}

/// Merges newly synced external links with existing local links without overwriting
/// user-added local links, user-customized labels, or user-selected primary link.
pub fn merge_external_and_local_links(
    existing_links: &[TodoLink],
    old_primary_link: &str,
    incoming_links: &[TodoLink],
) -> (String, Vec<TodoLink>) {
    let user_primary_url = existing_links
        .iter()
        .find(|l| l.is_primary)
        .map(|l| l.url.trim().to_string())
        .filter(|u| !u.is_empty());

    let mut merged: Vec<TodoLink> = Vec::new();
    for item in incoming_links {
        let url = item.url.trim();
        if url.is_empty() || validate_external_url(url).is_err() {
            continue;
        }
        if merged.iter().any(|l| l.url == url) {
            continue;
        }
        let mut label = item.label.trim().to_string();
        if label.is_empty() {
            if let Some(prev) = existing_links.iter().find(|l| l.url == url && !l.label.is_empty())
            {
                label = prev.label.clone();
            }
        }
        merged.push(TodoLink {
            label,
            url: url.to_string(),
            is_primary: item.is_primary,
        });
    }

    let old_primary = old_primary_link.trim();
    for prev in existing_links {
        let url = prev.url.trim();
        if url.is_empty() || merged.iter().any(|l| l.url == url) {
            continue;
        }
        // If external sync updated/replaced the old primary link, do not duplicate the stale primary link
        // unless the user explicitly marked a different local link as primary.
        if !old_primary.is_empty() && url == old_primary && !incoming_links.is_empty() && !prev.is_primary {
            continue;
        }
        merged.push(TodoLink {
            label: prev.label.trim().to_string(),
            url: url.to_string(),
            is_primary: prev.is_primary,
        });
    }

    // Preserve user's explicit primary choice if that URL still exists in merged;
    // otherwise respect incoming primary, or fallback to first.
    let chosen_idx = user_primary_url
        .as_deref()
        .and_then(|u| merged.iter().position(|l| l.url == u))
        .or_else(|| merged.iter().position(|l| l.is_primary))
        .unwrap_or(0);

    for (idx, item) in merged.iter_mut().enumerate() {
        item.is_primary = idx == chosen_idx;
    }

    let primary = merged
        .get(chosen_idx)
        .map(|l| l.url.clone())
        .unwrap_or_default();
    (primary, merged)
}

pub fn validate_todo_fields(
    title: &str,
    link: &str,
    kind: TodoKind,
    schedule: &Schedule,
    remind_before_minutes: Option<u16>,
) -> Result<(), DomainError> {
    if title.trim().is_empty() {
        return Err(DomainError::Validation("title cannot be empty".into()));
    }
    validate_external_url(link)?;

    match schedule {
        Schedule::None => {
            if kind == TodoKind::Meeting {
                return Err(DomainError::Validation(
                    "meeting must have a timed schedule with end_at".into(),
                ));
            }
        }
        Schedule::AllDay {
            start_date,
            end_date,
        } => {
            if kind == TodoKind::Meeting {
                return Err(DomainError::Validation(
                    "meeting cannot use all_day schedule".into(),
                ));
            }
            let start = NaiveDate::parse_from_str(start_date, "%Y-%m-%d")
                .map_err(|_| DomainError::Validation("invalid start_date format".into()))?;
            let end = NaiveDate::parse_from_str(end_date, "%Y-%m-%d")
                .map_err(|_| DomainError::Validation("invalid end_date format".into()))?;
            if end < start {
                return Err(DomainError::Validation(
                    "end_date must be >= start_date".into(),
                ));
            }
        }
        Schedule::Timed { start_at, end_at } => {
            if let Some(end) = end_at {
                if *end <= *start_at {
                    return Err(DomainError::Validation(
                        "end_at must be greater than start_at".into(),
                    ));
                }
            } else if kind == TodoKind::Meeting {
                return Err(DomainError::Validation(
                    "meeting must have end_at > start_at".into(),
                ));
            }
        }
    }

    if let Some(mins) = remind_before_minutes {
        if !matches!(schedule, Schedule::Timed { .. }) {
            return Err(DomainError::Validation(
                "reminder is only allowed on timed schedules".into(),
            ));
        }
        if !ALLOWED_REMIND_MINUTES.contains(&mins) {
            return Err(DomainError::Validation(format!(
                "unsupported remind_before_minutes: {mins}"
            )));
        }
    }

    Ok(())
}

pub fn normalize_and_validate_recurrence(
    rule: Option<RecurrenceRule>,
    schedule: &Schedule,
) -> Result<Option<RecurrenceRule>, DomainError> {
    let Some(mut rule) = rule else {
        return Ok(None);
    };
    if matches!(schedule, Schedule::None) {
        return Ok(None);
    }
    if rule.interval == 0 || rule.interval > 365 {
        return Err(DomainError::Validation(
            "recurrence interval must be between 1 and 365".into(),
        ));
    }
    if rule.freq == RecurrenceFreq::Weekly {
        for &d in &rule.weekdays {
            if !(1..=7).contains(&d) {
                return Err(DomainError::Validation(
                    "recurrence weekdays must be in 1..=7 (Mon..Sun)".into(),
                ));
            }
        }
        rule.weekdays.sort_unstable();
        rule.weekdays.dedup();
    } else {
        rule.weekdays.clear();
    }
    if let Some(ref mut until) = rule.until_date {
        let trimmed = until.trim().to_string();
        if trimmed.is_empty() {
            rule.until_date = None;
        } else {
            NaiveDate::parse_from_str(&trimmed, "%Y-%m-%d").map_err(|_| {
                DomainError::Validation("invalid recurrence until_date format (YYYY-MM-DD)".into())
            })?;
            *until = trimmed;
        }
    }
    Ok(Some(rule))
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
}

fn add_months_clamped(date: NaiveDate, months: i32) -> Option<NaiveDate> {
    let total = date.year() * 12 + (date.month() as i32 - 1) + months;
    let year = total.div_euclid(12);
    let month = (total.rem_euclid(12) + 1) as u32;
    let day = date.day().min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day)
}

pub fn compute_next_date(start: NaiveDate, rule: &RecurrenceRule) -> Option<NaiveDate> {
    let interval = rule.interval.max(1) as i64;
    let next = match rule.freq {
        RecurrenceFreq::Daily => start.checked_add_signed(Duration::days(interval))?,
        RecurrenceFreq::Weekdays => {
            let mut d = start.checked_add_signed(Duration::days(1))?;
            while d.weekday().number_from_monday() > 5 {
                d = d.checked_add_signed(Duration::days(1))?;
            }
            d
        }
        RecurrenceFreq::Weekly => {
            if rule.weekdays.is_empty() {
                start.checked_add_signed(Duration::days(interval * 7))?
            } else {
                let mut days = rule.weekdays.clone();
                days.sort_unstable();
                days.dedup();
                let cur_wd = start.weekday().number_from_monday() as u8;
                if let Some(&next_wd) = days.iter().find(|&&wd| wd > cur_wd) {
                    start.checked_add_signed(Duration::days((next_wd - cur_wd) as i64))?
                } else {
                    let week_mon = start.checked_sub_signed(Duration::days((cur_wd - 1) as i64))?;
                    let target_mon = week_mon.checked_add_signed(Duration::days(interval * 7))?;
                    target_mon.checked_add_signed(Duration::days((days[0] - 1) as i64))?
                }
            }
        }
        RecurrenceFreq::Monthly => add_months_clamped(start, interval as i32)?,
        RecurrenceFreq::Yearly => add_months_clamped(start, (interval as i32) * 12)?,
    };

    if let Some(ref until_str) = rule.until_date {
        if let Ok(until) = NaiveDate::parse_from_str(until_str, "%Y-%m-%d") {
            if next > until {
                return None;
            }
        }
    }
    Some(next)
}

pub fn compute_next_schedule(schedule: &Schedule, rule: &RecurrenceRule) -> Option<Schedule> {
    match schedule {
        Schedule::None => None,
        Schedule::AllDay {
            start_date,
            end_date,
        } => {
            let start = NaiveDate::parse_from_str(start_date, "%Y-%m-%d").ok()?;
            let end = NaiveDate::parse_from_str(end_date, "%Y-%m-%d").ok()?;
            let span_days = (end - start).num_days().max(0);
            let next_start = compute_next_date(start, rule)?;
            let next_end = next_start.checked_add_signed(Duration::days(span_days))?;
            Some(Schedule::AllDay {
                start_date: next_start.format("%Y-%m-%d").to_string(),
                end_date: next_end.format("%Y-%m-%d").to_string(),
            })
        }
        Schedule::Timed { start_at, end_at } => {
            let local_start = Local.timestamp_opt(*start_at, 0).single()?;
            let next_date = compute_next_date(local_start.date_naive(), rule)?;
            let next_naive = next_date.and_time(local_start.time());
            let next_local = Local
                .from_local_datetime(&next_naive)
                .earliest()
                .or_else(|| Local.from_local_datetime(&next_naive).latest())?;
            let next_start_at = next_local.timestamp();
            let next_end_at = end_at.map(|e| next_start_at + (e - *start_at));
            Some(Schedule::Timed {
                start_at: next_start_at,
                end_at: next_end_at,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meeting_requires_timed_with_end() {
        assert!(validate_todo_fields("Standup", "", TodoKind::Meeting, &Schedule::None, None).is_err());
        assert!(validate_todo_fields(
            "Standup",
            "",
            TodoKind::Meeting,
            &Schedule::Timed {
                start_at: 1000,
                end_at: None
            },
            None
        )
        .is_err());
        assert!(validate_todo_fields(
            "Standup",
            "https://teams.microsoft.com/l/meetup-join/demo",
            TodoKind::Meeting,
            &Schedule::Timed {
                start_at: 1000,
                end_at: Some(2000)
            },
            Some(10)
        )
        .is_ok());
        assert!(validate_todo_fields(
            "Bad Link",
            "javascript:alert(1)",
            TodoKind::Task,
            &Schedule::None,
            None
        )
        .is_err());
    }

    #[test]
    fn reminder_rejected_on_all_day() {
        let sched = Schedule::AllDay {
            start_date: "2026-12-15".into(),
            end_date: "2026-12-15".into(),
        };
        assert!(validate_todo_fields("Report", "", TodoKind::Task, &sched, Some(10)).is_err());
        assert!(validate_todo_fields("Report", "", TodoKind::Task, &sched, None).is_ok());
    }
}
