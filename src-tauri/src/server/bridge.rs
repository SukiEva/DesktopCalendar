use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::commands::WindowLayoutPatch;
use crate::domain::{
    AppSettings, CreateSourceInput, CreateTodoInput, DomainError, Schedule, SourceType,
    UpdateSourceInput, UpdateTodoInput,
};
use crate::server::{bump_data_version, check_auth, current_data_version, json_error, PushAppState};
use crate::sync::{SyncEngine, SyncPayload};

#[derive(Debug, Deserialize)]
pub struct BridgeRequest {
    pub command: String,
    #[serde(default)]
    pub args: Value,
}

pub(crate) async fn version_handler(State(state): State<PushAppState>, headers: HeaderMap) -> Response {
    if let Err(resp) = check_auth(&headers, &state.token) {
        return resp;
    }
    Json(json!({ "version": current_data_version() })).into_response()
}

fn parse_arg<T: serde::de::DeserializeOwned>(args: &Value, key: &str) -> Result<T, Response> {
    let val = args.get(key).cloned().unwrap_or(Value::Null);
    serde_json::from_value::<T>(val).map_err(|e| {
        json_error(
            StatusCode::BAD_REQUEST,
            "INVALID_ARGS",
            format!("invalid argument '{key}': {e}"),
        )
    })
}

fn map_domain_err(err: DomainError) -> Response {
    match err {
        DomainError::Validation(msg) => json_error(StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION", msg),
        DomainError::NotFound(msg) => json_error(StatusCode::NOT_FOUND, "NOT_FOUND", msg),
        other => json_error(StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", other.to_string()),
    }
}

fn notify_change(state: &PushAppState) {
    bump_data_version();
    if let Some(cb) = &state.on_change {
        cb();
    }
}

pub(crate) async fn bridge_handler(
    State(state): State<PushAppState>,
    headers: HeaderMap,
    Json(req): Json<BridgeRequest>,
) -> Response {
    if let Err(resp) = check_auth(&headers, &state.token) {
        return resp;
    }

    let args = &req.args;
    match req.command.as_str() {
        "list_todos" => {
            let include_completed = args
                .get("includeCompleted")
                .or_else(|| args.get("include_completed"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            match state.db.list_todos(include_completed) {
                Ok(list) => Json(list).into_response(),
                Err(e) => map_domain_err(e),
            }
        }
        "create_todo" => {
            let input: CreateTodoInput = match parse_arg(args, "input") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.create_todo(input) {
                Ok(todo) => {
                    notify_change(&state);
                    Json(todo).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "update_todo" => {
            let input: UpdateTodoInput = match parse_arg(args, "input") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.update_todo(input) {
                Ok(todo) => {
                    notify_change(&state);
                    Json(todo).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "toggle_todo_complete" => {
            let id: String = match parse_arg(args, "id") {
                Ok(v) => v,
                Err(r) => return r,
            };
            let completed: bool = match parse_arg(args, "completed") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.toggle_todo_complete(&id, completed) {
                Ok(todo) => {
                    notify_change(&state);
                    Json(todo).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "delete_todo" => {
            let id: String = match parse_arg(args, "id") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.delete_todo(&id) {
                Ok(()) => {
                    notify_change(&state);
                    Json(json!({ "ok": true })).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "reorder_todos" => {
            let ordered_ids: Vec<String> = match args
                .get("orderedIds")
                .or_else(|| args.get("ordered_ids"))
                .cloned()
                .ok_or_else(|| {
                    json_error(
                        StatusCode::BAD_REQUEST,
                        "INVALID_ARGS",
                        "missing orderedIds",
                    )
                })
                .and_then(|v| {
                    serde_json::from_value(v).map_err(|e| {
                        json_error(StatusCode::BAD_REQUEST, "INVALID_ARGS", e.to_string())
                    })
                }) {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.reorder_todos(&ordered_ids) {
                Ok(()) => {
                    notify_change(&state);
                    Json(json!({ "ok": true })).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "reschedule_todos" => {
            let items: Vec<crate::commands::RescheduleTodoItem> = match parse_arg(args, "items") {
                Ok(v) => v,
                Err(r) => return r,
            };
            let pairs: Vec<(String, Schedule)> =
                items.into_iter().map(|i| (i.id, i.schedule)).collect();
            match state.db.reschedule_todos(&pairs) {
                Ok(count) => {
                    if count > 0 {
                        notify_change(&state);
                    }
                    Json(count).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "get_settings" => match state.db.get_settings() {
            Ok(s) => Json(s).into_response(),
            Err(e) => map_domain_err(e),
        },
        "update_settings" => {
            let settings: AppSettings = match parse_arg(args, "settings") {
                Ok(v) => v,
                Err(r) => return r,
            };
            // Preserve local_push server settings from bridge to avoid cutting off active connection
            let mut merged = settings;
            if let Ok(current) = state.db.get_settings() {
                merged.local_push = current.local_push;
            }
            match state.db.save_settings(&merged) {
                Ok(()) => {
                    notify_change(&state);
                    Json(merged).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "save_window_layout" => {
            let patch: WindowLayoutPatch = match parse_arg(args, "patch") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.get_window_settings() {
                Ok(mut ws) => {
                    if let Some(ratio) = patch.split_ratio {
                        ws.split_ratio = ratio.clamp(0.25, 0.72);
                    }
                    if let Some(v) = patch.left_collapsed {
                        ws.left_collapsed = v;
                    }
                    if let Some(v) = patch.right_collapsed {
                        ws.right_collapsed = v;
                    }
                    if let Some(tab) = patch.left_tab {
                        if matches!(tab.as_str(), "quadrant" | "list") {
                            ws.left_tab = tab;
                        }
                    }
                    if let Some(cv) = patch.calendar_view {
                        if matches!(cv.as_str(), "month" | "week" | "day") {
                            ws.calendar_view = cv;
                        }
                    }
                    if let Some(tm) = patch.theme_mode {
                        if matches!(tm.as_str(), "light" | "dark" | "system") {
                            ws.theme_mode = tm;
                        }
                    }
                    if let Some(lt) = patch.light_theme {
                        if !lt.is_empty() && lt.len() <= 32 {
                            ws.light_theme = lt;
                        }
                    }
                    if let Some(dt) = patch.dark_theme {
                        if !dt.is_empty() && dt.len() <= 32 {
                            ws.dark_theme = dt;
                        }
                    }
                    if let Some(loc) = patch.locale {
                        if matches!(loc.as_str(), "zh-CN" | "en-US") {
                            ws.locale = loc;
                        }
                    }
                    if let Some(ff) = patch.font_family {
                        if !ff.trim().is_empty() && ff.len() <= 128 {
                            ws.font_family = ff;
                        }
                    }
                    if let Some(fs) = patch.font_size {
                        ws.font_size = fs.clamp(12, 22);
                    }
                    match state.db.save_window_settings(&ws) {
                        Ok(()) => {
                            notify_change(&state);
                            Json(json!({ "ok": true })).into_response()
                        }
                        Err(e) => map_domain_err(e),
                    }
                }
                Err(e) => map_domain_err(e),
            }
        }
        "export_backup_json" => match state.db.export_backup_json() {
            Ok(data) => Json(data).into_response(),
            Err(e) => map_domain_err(e),
        },
        "restore_backup_json" => {
            let content: String = match args
                .get("rawJson")
                .or_else(|| args.get("content"))
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .ok_or_else(|| {
                    json_error(
                        StatusCode::BAD_REQUEST,
                        "INVALID_ARGS",
                        "missing rawJson",
                    )
                }) {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.restore_backup_json(&content) {
                Ok(report) => {
                    notify_change(&state);
                    Json(report).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "apply_sync_rules_to_existing" => match SyncEngine::apply_rules_to_existing(&state.db) {
            Ok(report) => {
                if report.updated > 0 {
                    notify_change(&state);
                }
                Json(report).into_response()
            }
            Err(e) => map_domain_err(e),
        },
        "list_sources" => match state.db.list_sources() {
            Ok(list) => Json(list).into_response(),
            Err(e) => map_domain_err(e),
        },
        "create_source" => {
            let input: CreateSourceInput = match parse_arg(args, "input") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.create_source(input) {
                Ok(src) => {
                    notify_change(&state);
                    Json(src).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "update_source" => {
            let input: UpdateSourceInput = match parse_arg(args, "input") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.update_source(input) {
                Ok(src) => {
                    notify_change(&state);
                    Json(src).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "delete_source" => {
            let id: String = match parse_arg(args, "id") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.delete_source(&id) {
                Ok(()) => {
                    notify_change(&state);
                    Json(json!({ "ok": true })).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "trigger_source_sync" => {
            let id: String = match parse_arg(args, "id") {
                Ok(v) => v,
                Err(r) => return r,
            };
            let source = match state.db.get_source(&id) {
                Ok(s) => s,
                Err(e) => return map_domain_err(e),
            };
            let sync_res = if source.source_type == SourceType::Plugin {
                let Some(reg) = &state.registry else {
                    return json_error(
                        StatusCode::BAD_REQUEST,
                        "PLUGIN_UNAVAILABLE",
                        "plugin registry unavailable",
                    );
                };
                crate::plugins::provider::sync_plugin_source(&state.db, reg, &id).await
            } else {
                let proxy_settings = state.db.get_settings().map(|s| s.proxy).unwrap_or_default();
                let client = match crate::net::build_http_client(
                    &proxy_settings,
                    crate::net::ProxyScope::Feeds,
                    Duration::from_secs(20),
                    false,
                ) {
                    Ok(c) => c,
                    Err(msg) => {
                        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "SYNC_FAILED", msg);
                    }
                };
                SyncEngine::sync_pull_source(&state.db, &id, client).await
            };
            match sync_res {
                Ok(report) => {
                    notify_change(&state);
                    Json(report).into_response()
                }
                Err(e) => json_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "SYNC_FAILED",
                    e.to_string(),
                ),
            }
        }
        "import_local_file" => {
            let payload = args.get("input").unwrap_or(args);
            let filename = payload
                .get("name")
                .or_else(|| payload.get("filename"))
                .and_then(Value::as_str)
                .unwrap_or("imported.ics")
                .to_string();
            let format = payload
                .get("format")
                .and_then(Value::as_str)
                .unwrap_or("ics")
                .to_ascii_lowercase();
            let content: String = match payload.get("content").and_then(Value::as_str) {
                Some(s) => s.to_string(),
                None => {
                    return json_error(
                        StatusCode::BAD_REQUEST,
                        "INVALID_ARGS",
                        "missing content",
                    );
                }
            };
            let show_in_todos = payload
                .get("show_in_todos")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let now = Utc::now().timestamp();
            let items = match crate::commands::parse_local_import_items(&format, &content, now) {
                Ok(v) => v,
                Err(e) => {
                    return json_error(StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION", e.message);
                }
            };
            let is_json = format.eq_ignore_ascii_case("json");
            let src_type = if is_json {
                SourceType::HttpPull
            } else {
                SourceType::Ics
            };
            let created_src = match state.db.create_source(CreateSourceInput {
                name: filename.clone(),
                source_type: src_type,
                enabled: false,
                config_json: json!({
                    "local_import": true,
                    "format": format,
                    "show_in_todos": show_in_todos,
                }),
            }) {
                Ok(s) => s,
                Err(e) => return map_domain_err(e),
            };
            match SyncEngine::apply_payload(
                &state.db,
                &created_src.id,
                SyncPayload::FullSnapshot(items),
                false,
                false,
            ) {
                Ok(report) => {
                    let _ = state.db.record_source_sync_status(&created_src.id, true, None);
                    notify_change(&state);
                    Json(report).into_response()
                }
                Err(e) => map_domain_err(e),
            }
        }
        "get_platform_capabilities" => Json(json!({
            "os": std::env::consts::OS,
            "outlook_local_available": cfg!(target_os = "windows"),
        }))
        .into_response(),
        "open_external_url" => {
            let url: String = match parse_arg(args, "url") {
                Ok(v) => v,
                Err(r) => return r,
            };
            let trimmed = url.trim().to_string();
            if trimmed.is_empty() {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "VALIDATION_ERROR",
                    "url cannot be empty",
                );
            }
            if let Err(e) = crate::domain::validate_external_url(&trimmed) {
                return map_domain_err(e);
            }
            match tokio::task::spawn_blocking(move || crate::platform::open_external_url(&trimmed))
                .await
            {
                Ok(Ok(())) => Json(json!({ "ok": true })).into_response(),
                Ok(Err(msg)) => json_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "OPEN_URL_FAILED",
                    msg,
                ),
                Err(e) => json_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "OPEN_URL_FAILED",
                    e.to_string(),
                ),
            }
        }
        "list_system_fonts" => match crate::commands::list_system_fonts().await {
            Ok(fonts) => Json(fonts).into_response(),
            Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "FONT_ERROR", e.message),
        },
        "test_ai_connection" => {
            let ai: crate::domain::AiSettings = match parse_arg(args, "ai") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match crate::commands::test_ai_connection_inner(&state.db, ai).await {
                Ok(reply) => Json(reply).into_response(),
                Err(e) => json_error(StatusCode::BAD_REQUEST, "AI_ERROR", e.message),
            }
        }
        "generate_ai_report" => {
            let period: String = match parse_arg(args, "period") {
                Ok(v) => v,
                Err(r) => return r,
            };
            let markdown_context: String = match args
                .get("markdownContext")
                .or_else(|| args.get("markdown_context"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| {
                    json_error(
                        StatusCode::BAD_REQUEST,
                        "INVALID_ARGS",
                        "missing markdownContext",
                    )
                }) {
                Ok(v) => v,
                Err(r) => return r,
            };
            let locale: String = match parse_arg(args, "locale") {
                Ok(v) => v,
                Err(r) => return r,
            };
            match crate::commands::generate_ai_report_inner(
                &state.db,
                period,
                markdown_context,
                locale,
            )
            .await
            {
                Ok(report) => Json(report).into_response(),
                Err(e) => json_error(StatusCode::BAD_REQUEST, "AI_ERROR", e.message),
            }
        }
        "check_for_updates" => match crate::commands::check_for_updates_inner(&state.db).await {
            Ok(res) => Json(res).into_response(),
            Err(e) => json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "UPDATE_CHECK_FAILED",
                e.message,
            ),
        },
        "list_plugins" => match &state.registry {
            Some(reg) => {
                Json(crate::commands::build_plugin_list_response(&state.db, reg)).into_response()
            }
            None => Json(json!({ "plugins": [], "errors": [], "pluginsDir": "" })).into_response(),
        },
        "reload_plugins" => match &state.registry {
            Some(reg) => {
                reg.reload();
                Json(crate::commands::build_plugin_list_response(&state.db, reg)).into_response()
            }
            None => Json(json!({ "plugins": [], "errors": [], "pluginsDir": "" })).into_response(),
        },
        "get_plugin_source_logs" => {
            let source_id: String = match args
                .get("sourceId")
                .or_else(|| args.get("source_id"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| {
                    json_error(
                        StatusCode::BAD_REQUEST,
                        "INVALID_ARGS",
                        "missing sourceId",
                    )
                }) {
                Ok(v) => v,
                Err(r) => return r,
            };
            match state.db.get_plugin_sync_logs(&source_id) {
                Ok(logs) => Json(logs).into_response(),
                Err(e) => map_domain_err(e),
            }
        }
        other => json_error(
            StatusCode::BAD_REQUEST,
            "UNKNOWN_COMMAND",
            format!("unsupported bridge command: {other}"),
        ),
    }
}
