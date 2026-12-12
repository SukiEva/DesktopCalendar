use std::net::SocketAddr;
use std::sync::Mutex;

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

#[derive(Clone)]
struct PushAppState {
    app: AppHandle,
    token: String,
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

    let db = state.app.state::<Database>();
    let source = match db.get_source(&source_id) {
        Ok(s) => s,
        Err(DomainError::NotFound(_)) => {
            return json_error(
                StatusCode::NOT_FOUND,
                "SOURCE_NOT_FOUND",
                format!("source '{source_id}' not found"),
            );
        }
        Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", e.to_string()),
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
            Err(e) => return json_error(StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR", e.to_string()),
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

    match SyncEngine::apply_payload(&db, &source_id, payload, default_important, default_urgent) {
        Ok(report) => {
            let _ = db.record_source_sync_status(&source_id, true, None);
            let _ = state.app.emit(
                "todos:changed",
                serde_json::json!({ "reason": "local_push" }),
            );
            (StatusCode::OK, Json(report)).into_response()
        }
        Err(DomainError::Validation(msg)) => {
            json_error(StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR", msg)
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", e.to_string()),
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
    let db = state.app.state::<Database>();
    match db.delete_external_item(&source_id, &external_id) {
        Ok(deleted) => {
            let _ = state.app.emit(
                "todos:changed",
                serde_json::json!({ "reason": "local_push" }),
            );
            (StatusCode::OK, Json(serde_json::json!({ "deleted": deleted }))).into_response()
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", e.to_string()),
    }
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
        let state = PushAppState {
            app,
            token: cfg.token.clone(),
        };

        tauri::async_runtime::spawn(async move {
            let router = Router::new()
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
                .with_state(state);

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
