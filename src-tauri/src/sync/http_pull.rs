use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, ETAG, IF_NONE_MATCH};
use serde::Deserialize;

use crate::domain::{Schedule, TodoKind, TodoLink};
use crate::sync::{ExternalTodo, FetchOutcome, SourceError, SyncContext, SyncPayload, TodoSource};

#[derive(Debug, Clone, Deserialize)]
pub struct HttpPullConfig {
    pub url: String,
    #[serde(default = "default_method")]
    pub method: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default = "default_poll_minutes")]
    pub poll_interval_minutes: u32,
    #[serde(default)]
    pub default_important: bool,
    #[serde(default)]
    pub default_urgent: bool,
}

fn default_method() -> String {
    "GET".to_string()
}

fn default_poll_minutes() -> u32 {
    15
}

/// Wire JSON representation matching docs/api-contracts.md Section 2.1
#[derive(Debug, Clone, Deserialize)]
pub struct ExternalTodoWire {
    pub external_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub links: Vec<TodoLink>,
    #[serde(default)]
    pub kind: TodoKind,
    pub schedule: ScheduleWire,
    pub important: Option<bool>,
    pub urgent: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScheduleWire {
    None,
    AllDay {
        start_date: String,
        end_date: String,
    },
    Timed {
        /// Accepts either RFC 3339 string ("2026-12-15T14:00:00+08:00") or Unix seconds
        start_at: TimestampWire,
        end_at: Option<TimestampWire>,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum TimestampWire {
    Rfc3339(String),
    UnixSec(i64),
}

impl TimestampWire {
    pub fn to_unix_sec(&self) -> Result<i64, SourceError> {
        match self {
            Self::UnixSec(sec) => Ok(*sec),
            Self::Rfc3339(raw) => DateTime::parse_from_rfc3339(raw)
                .map(|dt| dt.timestamp())
                .map_err(|e| SourceError::Parse(format!("invalid RFC 3339 timestamp '{raw}': {e}"))),
        }
    }
}

impl ExternalTodoWire {
    pub fn into_external_todo(self) -> Result<ExternalTodo, SourceError> {
        let schedule = match self.schedule {
            ScheduleWire::None => Schedule::None,
            ScheduleWire::AllDay {
                start_date,
                end_date,
            } => {
                NaiveDate::parse_from_str(&start_date, "%Y-%m-%d")
                    .map_err(|e| SourceError::Parse(format!("invalid start_date '{start_date}': {e}")))?;
                NaiveDate::parse_from_str(&end_date, "%Y-%m-%d")
                    .map_err(|e| SourceError::Parse(format!("invalid end_date '{end_date}': {e}")))?;
                Schedule::AllDay {
                    start_date,
                    end_date,
                }
            }
            ScheduleWire::Timed { start_at, end_at } => Schedule::Timed {
                start_at: start_at.to_unix_sec()?,
                end_at: match end_at {
                    Some(end) => Some(end.to_unix_sec()?),
                    None => None,
                },
            },
        };

        let mut links = self.links;
        let has_explicit_primary = links.iter().any(|l| l.is_primary);
        if !self.link.trim().is_empty() && !links.iter().any(|l| l.url.trim() == self.link.trim()) {
            links.insert(
                0,
                TodoLink {
                    label: String::new(),
                    url: self.link.trim().to_string(),
                    is_primary: !has_explicit_primary,
                },
            );
        }
        let primary_link = links
            .iter()
            .find(|l| l.is_primary)
            .or_else(|| links.first())
            .map(|l| l.url.trim().to_string())
            .unwrap_or_else(|| self.link.trim().to_string());

        Ok(ExternalTodo {
            external_id: self.external_id,
            title: self.title,
            notes: self.notes,
            match_body: String::new(),
            link: primary_link,
            links,
            kind: self.kind,
            schedule,
            important: self.important,
            urgent: self.urgent,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct ItemsEnvelope {
    pub items: Vec<ExternalTodoWire>,
}

pub struct HttpPullSource {
    pub config: HttpPullConfig,
}

#[async_trait]
impl TodoSource for HttpPullSource {
    fn source_type(&self) -> &'static str {
        "http_pull"
    }

    async fn fetch(&self, ctx: &SyncContext) -> Result<FetchOutcome, SourceError> {
        let mut header_map = HeaderMap::new();
        for (k, v) in &self.config.headers {
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                header_map.insert(name, val);
            }
        }
        if let Some(etag) = &ctx.etag {
            if let Ok(val) = HeaderValue::from_str(etag) {
                header_map.insert(IF_NONE_MATCH, val);
            }
        }

        let req = match self.config.method.to_uppercase().as_str() {
            "POST" => ctx.http_client.post(&self.config.url),
            _ => ctx.http_client.get(&self.config.url),
        };

        let resp = req.headers(header_map).send().await?;
        if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
            return Ok(FetchOutcome {
                payload: None,
                next_etag: ctx.etag.clone(),
            });
        }
        if !resp.status().is_success() {
            return Err(SourceError::Parse(format!(
                "HTTP {} from {}",
                resp.status(),
                self.config.url
            )));
        }

        let next_etag = resp
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);

        let envelope: ItemsEnvelope = resp
            .json()
            .await
            .map_err(|e| SourceError::Parse(format!("invalid JSON body: {e}")))?;

        let mut todos = Vec::with_capacity(envelope.items.len());
        for wire in envelope.items {
            todos.push(wire.into_external_todo()?);
        }

        Ok(FetchOutcome {
            payload: Some(SyncPayload::FullSnapshot(todos)),
            next_etag,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap as AxumHeaders, StatusCode};
    use axum::routing::get;
    use axum::Router;

    #[tokio::test]
    async fn http_pull_handles_200_etag_and_304_not_modified() {
        let app = Router::new().route(
            "/todos",
            get(|headers: AxumHeaders| async move {
                if headers.get("if-none-match").and_then(|v| v.to_str().ok()) == Some("\"v1\"") {
                    return (StatusCode::NOT_MODIFIED, AxumHeaders::new(), String::new());
                }
                let mut resp_headers = AxumHeaders::new();
                resp_headers.insert("etag", "\"v1\"".parse().unwrap());
                resp_headers.insert("content-type", "application/json".parse().unwrap());
                let body = r#"{
                  "items": [
                    {
                      "external_id": "pull-1",
                      "title": "Pull Meeting",
                      "kind": "meeting",
                      "schedule": {
                        "kind": "timed",
                        "start_at": "2026-12-15T14:00:00+08:00",
                        "end_at": "2026-12-15T15:00:00+08:00"
                      },
                      "important": true
                    }
                  ]
                }"#
                .to_string();
                (StatusCode::OK, resp_headers, body)
            }),
        );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let src = HttpPullSource {
            config: HttpPullConfig {
                url: format!("http://{addr}/todos"),
                method: "GET".into(),
                headers: HashMap::new(),
                poll_interval_minutes: 15,
                default_important: false,
                default_urgent: false,
            },
        };

        let client = reqwest::Client::new();
        let first = src
            .fetch(&SyncContext {
                source_id: "src-http".into(),
                now_utc: 1_797_000_000,
                http_client: client.clone(),
                etag: None,
                include_body: false,
            })
            .await
            .unwrap();
        assert_eq!(first.next_etag.as_deref(), Some("\"v1\""));
        match first.payload {
            Some(SyncPayload::FullSnapshot(items)) => {
                assert_eq!(items.len(), 1);
                assert_eq!(items[0].title, "Pull Meeting");
                assert_eq!(items[0].kind, TodoKind::Meeting);
            }
            _ => panic!("expected FullSnapshot"),
        }

        let second = src
            .fetch(&SyncContext {
                source_id: "src-http".into(),
                now_utc: 1_797_000_100,
                http_client: client,
                etag: Some("\"v1\"".into()),
                include_body: false,
            })
            .await
            .unwrap();
        assert!(second.payload.is_none());

        server_task.abort();
    }
}
