pub mod bridge;
pub mod mcp;

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

static DATA_VERSION: AtomicU64 = AtomicU64::new(1);

pub fn bump_data_version() -> u64 {
    DATA_VERSION.fetch_add(1, Ordering::Relaxed) + 1
}

pub fn current_data_version() -> u64 {
    DATA_VERSION.load(Ordering::Relaxed)
}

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
pub(crate) struct PushAppState {
    pub(crate) db: Arc<Database>,
    pub(crate) token: String,
    pub(crate) on_change: Option<OnChangeCallback>,
    pub(crate) registry: Option<Arc<crate::plugins::registry::PluginRegistry>>,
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

pub(crate) fn json_error(status: StatusCode, code: &'static str, message: impl Into<String>) -> Response {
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

pub(crate) fn check_auth(headers: &HeaderMap, expected_token: &str) -> Result<(), Response> {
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
        .route("/api/v1/version", get(bridge::version_handler))
        .route("/api/v1/bridge", post(bridge::bridge_handler))
        .route(
            "/api/v1/sources/{source_id}/snapshot",
            put(put_snapshot_handler),
        )
        .route("/api/v1/sources/{source_id}/items", post(post_items_handler))
        .route(
            "/api/v1/sources/{source_id}/items/{external_id}",
            delete(delete_item_handler),
        )
        .route(
            "/mcp",
            post(mcp::mcp_post_handler)
                .get(mcp::mcp_get_handler)
                .delete(mcp::mcp_delete_handler),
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
        let registry = app
            .try_state::<Arc<crate::plugins::registry::PluginRegistry>>()
            .map(|r| r.inner().clone());
        let emit_app = app.clone();
        let state = PushAppState {
            db,
            token: cfg.token.clone(),
            on_change: Some(Arc::new(move || {
                bump_data_version();
                let _ = emit_app.emit(
                    "todos:changed",
                    serde_json::json!({ "reason": "local_push" }),
                );
            })),
            registry,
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
            registry: None,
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

    #[tokio::test]
    async fn mcp_streamable_http_e2e_lifecycle() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let state = PushAppState {
            db: db.clone(),
            token: "mcp-secret".into(),
            on_change: None,
            registry: None,
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, build_router(state)).await;
        });

        let client = reqwest::Client::new();
        let url = format!("http://{addr}/mcp");

        // 1. Unauthorized without Bearer token
        let unauth = client
            .post(&url)
            .json(&serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 2. initialize handshake
        let init: serde_json::Value = client
            .post(&url)
            .bearer_auth("mcp-secret")
            .json(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "1.0" } }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "desktop-calendar");

        // 3. notifications/initialized returns 202 Accepted
        let notif = client
            .post(&url)
            .bearer_auth("mcp-secret")
            .json(&serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .send()
            .await
            .unwrap();
        assert_eq!(notif.status(), StatusCode::ACCEPTED);

        // 4. tools/list returns all 8 tools
        let tools_res: serde_json::Value = client
            .post(&url)
            .bearer_auth("mcp-secret")
            .json(&serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(tools_res["result"]["tools"].as_array().unwrap().len(), 8);

        // 5. create_todo (timed meeting with link & RFC 3339 timestamps)
        let create_res: serde_json::Value = client
            .post(&url)
            .bearer_auth("mcp-secret")
            .json(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "create_todo",
                    "arguments": {
                        "title": "MCP Architecture Sync",
                        "kind": "meeting",
                        "important": true,
                        "urgent": true,
                        "link": "https://meet.google.com/mcp-demo",
                        "schedule": {
                            "kind": "timed",
                            "start_at": "2026-12-20T10:00:00Z",
                            "end_at": "2026-12-20T11:00:00Z"
                        },
                        "remind_before_minutes": 10
                    }
                }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(create_res["result"]["isError"], false);
        let created_text = create_res["result"]["content"][0]["text"].as_str().unwrap();
        let created_json: serde_json::Value = serde_json::from_str(created_text).unwrap();
        let todo_id = created_json["todo"]["id"].as_str().unwrap().to_string();
        assert_eq!(created_json["todo"]["quadrant"], "Q1");

        // 6. Validation error returns isError=true
        let bad_res: serde_json::Value = client
            .post(&url)
            .bearer_auth("mcp-secret")
            .json(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": {
                    "name": "create_todo",
                    "arguments": { "title": "Invalid Meeting", "kind": "meeting", "schedule": { "kind": "none" } }
                }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(bad_res["result"]["isError"], true);

        // 7. resources/read calendar://todos/quadrants includes our Q1 todo
        let read_res: serde_json::Value = client
            .post(&url)
            .bearer_auth("mcp-secret")
            .json(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "resources/read",
                "params": { "uri": "calendar://todos/quadrants" }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let quad_text = read_res["result"]["contents"][0]["text"].as_str().unwrap();
        assert!(quad_text.contains("MCP Architecture Sync"));

        // 8. complete_todo then delete_todo
        let comp_res: serde_json::Value = client
            .post(&url)
            .bearer_auth("mcp-secret")
            .json(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": 6,
                "method": "tools/call",
                "params": { "name": "complete_todo", "arguments": { "id": todo_id, "completed": true } }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(comp_res["result"]["isError"], false);

        let del_res: serde_json::Value = client
            .post(&url)
            .bearer_auth("mcp-secret")
            .json(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": 7,
                "method": "tools/call",
                "params": { "name": "delete_todo", "arguments": { "id": todo_id } }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(del_res["result"]["isError"], false);
        assert!(db.list_todos(true).unwrap().is_empty());

        server_task.abort();
    }

    #[tokio::test]
    async fn bridge_e2e_crud_and_version_bump() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let state = PushAppState {
            db: db.clone(),
            token: "bridge-secret".into(),
            on_change: None,
            registry: None,
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, build_router(state)).await;
        });

        let client = reqwest::Client::new();
        let base = format!("http://{addr}/api/v1");

        // 1. Unauthorized without token
        let unauth = client.get(format!("{base}/version")).send().await.unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 2. Read initial version
        let v1: serde_json::Value = client
            .get(format!("{base}/version"))
            .bearer_auth("bridge-secret")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let initial_ver = v1["version"].as_u64().unwrap();

        // 3. Create todo via bridge
        let created: serde_json::Value = client
            .post(format!("{base}/bridge"))
            .bearer_auth("bridge-secret")
            .json(&serde_json::json!({
                "command": "create_todo",
                "args": {
                    "input": {
                        "title": "Bridge Task",
                        "important": true,
                        "urgent": false
                    }
                }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let todo_id = created["id"].as_str().unwrap().to_string();
        assert_eq!(created["title"], "Bridge Task");

        // 4. Version bumped after write
        let v2: serde_json::Value = client
            .get(format!("{base}/version"))
            .bearer_auth("bridge-secret")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(v2["version"].as_u64().unwrap() > initial_ver);

        // 5. List todos via bridge
        let listed: Vec<serde_json::Value> = client
            .post(format!("{base}/bridge"))
            .bearer_auth("bridge-secret")
            .json(&serde_json::json!({
                "command": "list_todos",
                "args": { "includeCompleted": true }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["id"], todo_id);

        // 6. Toggle complete and delete
        let toggled: serde_json::Value = client
            .post(format!("{base}/bridge"))
            .bearer_auth("bridge-secret")
            .json(&serde_json::json!({
                "command": "toggle_todo_complete",
                "args": { "id": todo_id, "completed": true }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(toggled["completed_at"].is_number());

        let del_resp = client
            .post(format!("{base}/bridge"))
            .bearer_auth("bridge-secret")
            .json(&serde_json::json!({
                "command": "delete_todo",
                "args": { "id": todo_id }
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(del_resp.status(), StatusCode::OK);
        assert!(db.list_todos(true).unwrap().is_empty());

        // 7. open_external_url rejects non-http schemes
        let bad_url_resp = client
            .post(format!("{base}/bridge"))
            .bearer_auth("bridge-secret")
            .json(&serde_json::json!({
                "command": "open_external_url",
                "args": { "url": "javascript:alert(1)" }
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(bad_url_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 8. Settings & platform capabilities via bridge
        let settings_resp = client
            .post(format!("{base}/bridge"))
            .bearer_auth("bridge-secret")
            .json(&serde_json::json!({ "command": "get_settings", "args": {} }))
            .send()
            .await
            .unwrap();
        assert_eq!(settings_resp.status(), StatusCode::OK);

        let caps: serde_json::Value = client
            .post(format!("{base}/bridge"))
            .bearer_auth("bridge-secret")
            .json(&serde_json::json!({ "command": "get_platform_capabilities", "args": {} }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(caps["os"].is_string());

        server_task.abort();
    }
}
