use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;

use crate::db::Database;
use crate::domain::{DomainError, LocalPushSettings, SourceType};
use crate::sync::http_pull::ItemsEnvelope;
use crate::sync::{SyncEngine, SyncPayload};

type OnChangeCallback = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
struct PushAppState {
    db: Arc<Database>,
    token: String,
    on_change: Option<OnChangeCallback>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: ErrorDetail<'a>,
}

#[derive(Serialize)]
struct ErrorDetail<'a> {
    code: &'a str,
    message: String,
}

fn json_error(status: StatusCode, code: &'static str, message: impl Into<String>) -> Response {
    (
        status,
        Json(ErrorBody {
            error: ErrorDetail {
                code,
                message: message.into(),
            },
        }),
    )
        .into_response()
}

fn check_auth(headers: &HeaderMap, expected_token: &str) -> Result<(), Response> {
    let auth = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let expected = format!("Bearer {expected_token}");
    if auth == expected && !expected_token.is_empty() {
        Ok(())
    } else {
        Err(json_error(
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
            "missing or invalid Bearer token",
        ))
    }
}

async fn health_handler() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

async fn handle_push(
    state: PushAppState,
    headers: HeaderMap,
    source_id: String,
    envelope: ItemsEnvelope,
    is_snapshot: bool,
) -> Response {
    if let Err(resp) = check_auth(&headers, &state.token) {
        return resp;
    }

    let source = match state.db.get_source(&source_id) {
        Ok(s) => s,
        Err(DomainError::NotFound(_)) => {
            return json_error(
                StatusCode::NOT_FOUND,
                "SOURCE_NOT_FOUND",
                format!("source '{source_id}' not found"),
            );
        }
        Err(e) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                e.to_string(),
            )
        }
    };

    if source.source_type != SourceType::LocalPush {
        return json_error(
            StatusCode::BAD_REQUEST,
            "SOURCE_TYPE_MISMATCH",
            "target source is not a local_push source",
        );
    }

    let mut todos = Vec::with_capacity(envelope.items.len());
    for wire in envelope.items {
        match wire.into_external_todo() {
            Ok(t) => todos.push(t),
            Err(e) => {
                return json_error(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "VALIDATION_ERROR",
                    e.to_string(),
                )
            }
        }
    }

    let default_important = source
        .config_json
        .get("default_important")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let default_urgent = source
        .config_json
        .get("default_urgent")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let payload = if is_snapshot {
        SyncPayload::FullSnapshot(todos)
    } else {
        SyncPayload::UpsertOnly(todos)
    };

    match SyncEngine::apply_payload(
        &state.db,
        &source_id,
        payload,
        default_important,
        default_urgent,
    ) {
        Ok(report) => {
            let _ = state.db.record_source_sync_status(&source_id, true, None);
            if let Some(cb) = &state.on_change {
                cb();
            }
            (StatusCode::OK, Json(report)).into_response()
        }
        Err(DomainError::Validation(msg)) => {
            json_error(StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR", msg)
        }
        Err(e) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            e.to_string(),
        ),
    }
}

async fn put_snapshot_handler(
    State(state): State<PushAppState>,
    headers: HeaderMap,
    Path(source_id): Path<String>,
    Json(envelope): Json<ItemsEnvelope>,
) -> Response {
    handle_push(state, headers, source_id, envelope, true).await
}

async fn post_items_handler(
    State(state): State<PushAppState>,
    headers: HeaderMap,
    Path(source_id): Path<String>,
    Json(envelope): Json<ItemsEnvelope>,
) -> Response {
    handle_push(state, headers, source_id, envelope, false).await
}

async fn delete_item_handler(
    State(state): State<PushAppState>,
    headers: HeaderMap,
    Path((source_id, external_id)): Path<(String, String)>,
) -> Response {
    if let Err(resp) = check_auth(&headers, &state.token) {
        return resp;
    }
    match state.db.delete_external_item(&source_id, &external_id) {
        Ok(deleted) => {
            if let Some(cb) = &state.on_change {
                cb();
            }
            (StatusCode::OK, Json(serde_json::json!({ "deleted": deleted }))).into_response()
        }
        Err(e) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            e.to_string(),
        ),
    }
}

fn build_router(state: PushAppState) -> Router {
    Router::new()
        .route("/api/v1/health", get(health_handler))
        .route(
            "/api/v1/sources/{source_id}/snapshot",
            put(put_snapshot_handler),
        )
        .route("/api/v1/sources/{source_id}/items", post(post_items_handler))
        .route(
            "/api/v1/sources/{source_id}/items/{external_id}",
            delete(delete_item_handler),
        )
        .with_state(state)
}

pub struct LocalPushServerManager {
    shutdown_tx: Mutex<Option<oneshot::Sender<()>>>,
}

impl LocalPushServerManager {
    pub fn new() -> Self {
        Self {
            shutdown_tx: Mutex::new(None),
        }
    }

    pub fn stop(&self) {
        if let Some(tx) = self.shutdown_tx.lock().expect("server mutex").take() {
            let _ = tx.send(());
        }
    }

    pub fn reconfigure(&self, app: AppHandle, cfg: &LocalPushSettings) {
        self.stop();
        if !cfg.enabled {
            return;
        }

        let (tx, rx) = oneshot::channel::<()>();
        *self.shutdown_tx.lock().expect("server mutex") = Some(tx);

        let port = cfg.port;
        let db = app.state::<Arc<Database>>().inner().clone();
        let emit_app = app.clone();
        let state = PushAppState {
            db,
            token: cfg.token.clone(),
            on_change: Some(Arc::new(move || {
                let _ = emit_app.emit(
                    "todos:changed",
                    serde_json::json!({ "reason": "local_push" }),
                );
            })),
        };

        tauri::async_runtime::spawn(async move {
            let router = build_router(state);
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            if let Ok(listener) = tokio::net::TcpListener::bind(addr).await {
                let _ = axum::serve(listener, router)
                    .with_graceful_shutdown(async move {
                        let _ = rx.await;
                    })
                    .await;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::CreateSourceInput;

    #[tokio::test]
    async fn local_push_e2e_auth_post_put_delete_and_validation() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let src = db
            .create_source(CreateSourceInput {
                name: "CLI Push".into(),
                source_type: SourceType::LocalPush,
                enabled: true,
                config_json: serde_json::json!({}),
            })
            .unwrap();

        let state = PushAppState {
            db: db.clone(),
            token: "secret-token".into(),
            on_change: None,
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, build_router(state)).await;
        });

        let client = reqwest::Client::new();
        let base = format!("http://{addr}/api/v1");

        // 1. Health check requires no auth
        let health = client.get(format!("{base}/health")).send().await.unwrap();
        assert_eq!(health.status(), StatusCode::OK);

        // 2. Unauthorized without token
        let unauth = client
            .post(format!("{base}/sources/{}/items", src.id))
            .json(&serde_json::json!({ "items": [] }))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 3. POST /items incremental push
        let post_res = client
            .post(format!("{base}/sources/{}/items", src.id))
            .bearer_auth("secret-token")
            .json(&serde_json::json!({
                "items": [
                    {
                        "external_id": "cli-1",
                        "title": "Build Release",
                        "kind": "task",
                        "schedule": { "kind": "all_day", "start_date": "2026-12-20", "end_date": "2026-12-20" },
                        "important": true
                    }
                ]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(post_res.status(), StatusCode::OK);
        assert_eq!(db.list_todos(true).unwrap().len(), 1);

        // 4. 422 validation error for meeting without end_at
        let bad_meeting = client
            .post(format!("{base}/sources/{}/items", src.id))
            .bearer_auth("secret-token")
            .json(&serde_json::json!({
                "items": [
                    {
                        "external_id": "bad-m",
                        "title": "Broken Meeting",
                        "kind": "meeting",
                        "schedule": { "kind": "timed", "start_at": "2026-12-20T10:00:00Z" }
                    }
                ]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(bad_meeting.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 5. PUT /snapshot replaces with empty list -> removes uncompleted cli-1
        let snap_res = client
            .put(format!("{base}/sources/{}/snapshot", src.id))
            .bearer_auth("secret-token")
            .json(&serde_json::json!({ "items": [] }))
            .send()
            .await
            .unwrap();
        assert_eq!(snap_res.status(), StatusCode::OK);
        assert!(db.list_todos(true).unwrap().is_empty());

        // 6. POST then DELETE single item
        let _ = client
            .post(format!("{base}/sources/{}/items", src.id))
            .bearer_auth("secret-token")
            .json(&serde_json::json!({
                "items": [{ "external_id": "cli-2", "title": "Temp", "schedule": { "kind": "none" } }]
            }))
            .send()
            .await
            .unwrap();
        let del_res = client
            .delete(format!("{base}/sources/{}/items/cli-2", src.id))
            .bearer_auth("secret-token")
            .send()
            .await
            .unwrap();
        assert_eq!(del_res.status(), StatusCode::OK);
        assert!(db.list_todos(true).unwrap().is_empty());

        server_task.abort();
    }
}
