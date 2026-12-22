use chrono::NaiveDate;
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

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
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
    pub kind: TodoKind,
    pub important: bool,
    pub urgent: bool,
    pub schedule: Schedule,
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
    pub kind: TodoKind,
    #[serde(default)]
    pub important: bool,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default)]
    pub schedule: Schedule,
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
    pub kind: Option<TodoKind>,
    pub important: Option<bool>,
    pub urgent: Option<bool>,
    pub schedule: Option<Schedule>,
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
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            autostart: false,
            global_shortcut: "CmdOrCtrl+Shift+D".to_string(),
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
}

impl Default for ProxyScopes {
    fn default() -> Self {
        Self {
            updates: true,
            feeds: true,
            plugins: true,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppSettings {
    pub window: WindowSettings,
    pub reminders: ReminderSettings,
    pub general: GeneralSettings,
    pub local_push: LocalPushSettings,
    #[serde(default)]
    pub proxy: ProxySettings,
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
