use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::domain::{
    CreateTodoInput, DomainError, Quadrant, RecurrenceRule, Schedule, SourceType, Todo, TodoKind,
    UpdateTodoInput,
};
use crate::server::{check_auth, PushAppState};
use crate::sync::http_pull::ItemsEnvelope;
use crate::sync::{SyncEngine, SyncPayload};

const MCP_PROTOCOL_VERSION: &str = "2025-03-26";

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    #[allow(dead_code)]
    pub jsonrpc: Option<String>,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Option<Value>,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i32,
    message: String,
}

fn rpc_ok(id: Value, result: Value) -> Response {
    (
        StatusCode::OK,
        Json(JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }),
    )
        .into_response()
}

fn rpc_err(id: Value, code: i32, message: impl Into<String>) -> Response {
    (
        StatusCode::OK,
        Json(JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
            }),
        }),
    )
        .into_response()
}

fn tool_ok(payload: Value) -> Value {
    let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

fn tool_err(message: impl Into<String>) -> Value {
    json!({
        "content": [{ "type": "text", "text": message.into() }],
        "isError": true
    })
}

pub(crate) async fn mcp_post_handler(
    State(state): State<PushAppState>,
    headers: HeaderMap,
    Json(req): Json<JsonRpcRequest>,
) -> Response {
    if let Err(resp) = check_auth(&headers, &state.token) {
        return resp;
    }

    // JSON-RPC notification (no id): acknowledge with 202 Accepted
    let Some(id) = req.id else {
        return StatusCode::ACCEPTED.into_response();
    };

    match req.method.as_str() {
        "initialize" => rpc_ok(
            id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false }
                },
                "serverInfo": {
                    "name": "desktop-calendar",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "instructions": "DesktopCalendar local MCP server. Manage four-quadrant todos, calendar schedules (none / all_day / timed), meetings, and external push sources."
            }),
        ),
        "ping" => rpc_ok(id, json!({})),
        "tools/list" => rpc_ok(id, json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let params = req.params.unwrap_or_else(|| json!({}));
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return rpc_err(id, -32602, "missing tool name");
            };
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let result = dispatch_tool(&state, name, args);
            rpc_ok(id, result)
        }
        "resources/list" => rpc_ok(id, json!({ "resources": resource_definitions() })),
        "resources/read" => {
            let params = req.params.unwrap_or_else(|| json!({}));
            let Some(uri) = params.get("uri").and_then(Value::as_str) else {
                return rpc_err(id, -32602, "missing resource uri");
            };
            match read_resource(&state.db, uri) {
                Ok(text) => rpc_ok(
                    id,
                    json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": "application/json",
                            "text": text
                        }]
                    }),
                ),
                Err(msg) => rpc_err(id, -32002, msg),
            }
        }
        other => rpc_err(id, -32601, format!("method not found: {other}")),
    }
}

pub(crate) async fn mcp_delete_handler(
    State(state): State<PushAppState>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = check_auth(&headers, &state.token) {
        return resp;
    }
    StatusCode::OK.into_response()
}

pub(crate) async fn mcp_get_handler() -> Response {
    StatusCode::METHOD_NOT_ALLOWED.into_response()
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "list_todos",
            "description": "List todos from DesktopCalendar with optional filters by completion status, quadrant (Q1-Q4), kind (task/meeting), parent_id, date range, or keyword.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "include_completed": { "type": "boolean", "default": false, "description": "Whether to include completed todos." },
                    "quadrant": { "type": "string", "enum": ["Q1", "Q2", "Q3", "Q4"], "description": "Filter by Eisenhower quadrant (Q1=important+urgent, Q2=important, Q3=urgent, Q4=neither)." },
                    "kind": { "type": "string", "enum": ["task", "meeting"], "description": "Filter by todo kind." },
                    "parent_id": { "type": ["string", "null"], "description": "Filter by parent todo ID (pass null for top-level todos only)." },
                    "date_from": { "type": "string", "description": "Inclusive start date filter (YYYY-MM-DD)." },
                    "date_to": { "type": "string", "description": "Inclusive end date filter (YYYY-MM-DD)." },
                    "query": { "type": "string", "description": "Case-insensitive substring search across title and notes." }
                }
            }
        },
        {
            "name": "get_today_agenda",
            "description": "Get today's scheduled todos & meetings, overdue uncompleted items, and Q1 (important & urgent) active items.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "create_todo",
            "description": "Create a new todo or meeting in DesktopCalendar. Meetings require schedule.kind='timed' with both start_at and end_at (> start_at).",
            "inputSchema": {
                "type": "object",
                "required": ["title"],
                "properties": {
                    "title": { "type": "string", "description": "Todo title (non-empty)." },
                    "parent_id": { "type": ["string", "null"], "description": "Optional parent todo ID to create a nested subtask." },
                    "notes": { "type": "string", "description": "Optional detailed notes." },
                    "link": { "type": "string", "description": "Optional http:// or https:// URL (e.g. meeting link or doc URL)." },
                    "kind": { "type": "string", "enum": ["task", "meeting"], "default": "task" },
                    "important": { "type": "boolean", "default": false },
                    "urgent": { "type": "boolean", "default": false },
                    "schedule": {
                        "type": "object",
                        "description": "Schedule object: {kind:'none'}, {kind:'all_day', start_date:'YYYY-MM-DD', end_date:'YYYY-MM-DD'}, or {kind:'timed', start_at:'RFC3339 or unix sec', end_at:'RFC3339 or unix sec'}."
                    },
                    "recurrence": {
                        "type": ["object", "null"],
                        "description": "Optional recurrence rule (requires schedule != none): {freq:'daily'|'weekdays'|'weekly'|'monthly'|'yearly', interval?:1, weekdays?:[1..7], until_date?:'YYYY-MM-DD'}."
                    },
                    "remind_before_minutes": {
                        "type": ["integer", "null"],
                        "enum": [0, 5, 10, 15, 30, 60, null],
                        "description": "Optional reminder lead time in minutes (only valid for timed schedules)."
                    }
                }
            }
        },
        {
            "name": "update_todo",
            "description": "Update an existing todo's fields by id. Only provided fields are modified.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string", "description": "Target todo ID." },
                    "parent_id": { "type": ["string", "null"], "description": "Set parent todo ID, or null to move to top-level." },
                    "title": { "type": "string" },
                    "notes": { "type": "string" },
                    "link": { "type": "string" },
                    "kind": { "type": "string", "enum": ["task", "meeting"] },
                    "important": { "type": "boolean" },
                    "urgent": { "type": "boolean" },
                    "schedule": { "type": "object" },
                    "recurrence": { "type": ["object", "null"], "description": "Set recurrence rule object or null to stop repeating." },
                    "remind_before_minutes": { "type": ["integer", "null"], "enum": [0, 5, 10, 15, 30, 60, null] }
                }
            }
        },
        {
            "name": "complete_todo",
            "description": "Mark a todo as completed or revert it back to active.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string", "description": "Target todo ID." },
                    "completed": { "type": "boolean", "default": true, "description": "true to complete, false to mark active." }
                }
            }
        },
        {
            "name": "delete_todo",
            "description": "Permanently delete a todo by id.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string", "description": "Target todo ID." }
                }
            }
        },
        {
            "name": "list_sources",
            "description": "List configured external calendar/todo sources (ICS, HTTP pull, local push) and their sync status.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "push_external_items",
            "description": "Upsert or replace items for a local_push external source using unidirectional field-ownership merge rules.",
            "inputSchema": {
                "type": "object",
                "required": ["source_id", "items"],
                "properties": {
                    "source_id": { "type": "string", "description": "ID of a local_push source from list_sources." },
                    "mode": { "type": "string", "enum": ["upsert", "snapshot"], "default": "upsert" },
                    "items": { "type": "array", "items": { "type": "object" }, "description": "Array of ExternalTodo objects with external_id, title, kind, schedule, link, etc." }
                }
            }
        }
    ])
}

fn resource_definitions() -> Value {
    json!([
        {
            "uri": "calendar://todos/today",
            "name": "Today's Agenda",
            "description": "Today's scheduled todos/meetings, overdue items, and Q1 urgent-important items.",
            "mimeType": "application/json"
        },
        {
            "uri": "calendar://todos/active",
            "name": "Active Todos",
            "description": "All uncompleted todos in DesktopCalendar.",
            "mimeType": "application/json"
        },
        {
            "uri": "calendar://todos/quadrants",
            "name": "Four-Quadrant Summary",
            "description": "Active todos grouped by Eisenhower quadrants Q1, Q2, Q3, and Q4.",
            "mimeType": "application/json"
        }
    ])
}

fn dispatch_tool(state: &PushAppState, name: &str, args: Value) -> Value {
    match name {
        "list_todos" => handle_list_todos(&state.db, args),
        "get_today_agenda" => handle_get_today_agenda(&state.db),
        "create_todo" => handle_create_todo(state, args),
        "update_todo" => handle_update_todo(state, args),
        "complete_todo" => handle_complete_todo(state, args),
        "delete_todo" => handle_delete_todo(state, args),
        "list_sources" => match state.db.list_sources() {
            Ok(sources) => tool_ok(json!({ "sources": sources })),
            Err(e) => tool_err(e.to_string()),
        },
        "push_external_items" => handle_push_external_items(state, args),
        other => tool_err(format!("unknown tool: {other}")),
    }
}

fn notify_changed(state: &PushAppState) {
    if let Some(cb) = &state.on_change {
        cb();
    }
}

fn parse_timestamp_value(v: &Value) -> Result<i64, String> {
    if let Some(sec) = v.as_i64() {
        return Ok(sec);
    }
    if let Some(s) = v.as_str() {
        if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
            return Ok(dt.timestamp());
        }
        // Also accept local naive datetime like "2026-12-13T14:30:00" or "2026-12-13 14:30"
        for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"] {
            if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(s, fmt) {
                if let Some(dt) = Local.from_local_datetime(&naive).earliest() {
                    return Ok(dt.timestamp());
                }
            }
        }
        return Err(format!("invalid timestamp '{s}' (expected RFC 3339 or unix seconds)"));
    }
    Err("timestamp must be an RFC 3339 string or unix epoch integer".into())
}

fn parse_schedule_value(v: &Value) -> Result<Schedule, String> {
    let kind = v
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| "schedule.kind is required ('none', 'all_day', or 'timed')".to_string())?;
    match kind {
        "none" => Ok(Schedule::None),
        "all_day" => {
            let start_date = v
                .get("start_date")
                .and_then(Value::as_str)
                .ok_or_else(|| "schedule.start_date is required for all_day".to_string())?
                .to_string();
            let end_date = v
                .get("end_date")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| start_date.clone());
            Ok(Schedule::AllDay {
                start_date,
                end_date,
            })
        }
        "timed" => {
            let start_val = v
                .get("start_at")
                .ok_or_else(|| "schedule.start_at is required for timed".to_string())?;
            let start_at = parse_timestamp_value(start_val)?;
            let end_at = match v.get("end_at") {
                None | Some(Value::Null) => None,
                Some(ev) => Some(parse_timestamp_value(ev)?),
            };
            Ok(Schedule::Timed { start_at, end_at })
        }
        other => Err(format!("unsupported schedule.kind: {other}")),
    }
}

fn parse_kind_str(s: &str) -> Result<TodoKind, String> {
    match s {
        "task" => Ok(TodoKind::Task),
        "meeting" => Ok(TodoKind::Meeting),
        other => Err(format!("invalid kind '{other}' (expected 'task' or 'meeting')")),
    }
}

fn todo_local_date_range(todo: &Todo) -> Option<(String, String)> {
    match &todo.schedule {
        Schedule::None => None,
        Schedule::AllDay {
            start_date,
            end_date,
        } => Some((start_date.clone(), end_date.clone())),
        Schedule::Timed { start_at, end_at } => {
            let start_str = Local
                .timestamp_opt(*start_at, 0)
                .single()
                .map(|dt| dt.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| {
                    Utc.timestamp_opt(*start_at, 0)
                        .single()
                        .map(|dt| dt.format("%Y-%m-%d").to_string())
                        .unwrap_or_default()
                });
            let end_str = end_at
                .and_then(|e| Local.timestamp_opt(e, 0).single())
                .map(|dt| dt.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| start_str.clone());
            Some((start_str, end_str))
        }
    }
}

fn todo_to_json(todo: &Todo) -> Value {
    let quadrant = match todo.quadrant() {
        Quadrant::Q1 => "Q1",
        Quadrant::Q2 => "Q2",
        Quadrant::Q3 => "Q3",
        Quadrant::Q4 => "Q4",
    };
    let schedule_json = match &todo.schedule {
        Schedule::None => json!({ "kind": "none" }),
        Schedule::AllDay {
            start_date,
            end_date,
        } => json!({
            "kind": "all_day",
            "start_date": start_date,
            "end_date": end_date
        }),
        Schedule::Timed { start_at, end_at } => json!({
            "kind": "timed",
            "start_at": start_at,
            "start_at_iso": Local.timestamp_opt(*start_at, 0).single().map(|d| d.to_rfc3339()),
            "end_at": end_at,
            "end_at_iso": end_at.and_then(|e| Local.timestamp_opt(e, 0).single()).map(|d| d.to_rfc3339()),
        }),
    };
    json!({
        "id": todo.id,
        "parent_id": todo.parent_id,
        "title": todo.title,
        "notes": todo.notes,
        "link": todo.link,
        "links": todo.links,
        "kind": todo.kind,
        "quadrant": quadrant,
        "important": todo.important,
        "urgent": todo.urgent,
        "schedule": schedule_json,
        "recurrence": todo.recurrence,
        "remind_before_minutes": todo.remind_before_minutes,
        "completed": todo.completed_at.is_some(),
        "completed_at": todo.completed_at,
        "source_id": todo.source_id,
    })
}

fn handle_list_todos(db: &Arc<crate::db::Database>, args: Value) -> Value {
    let include_completed = args
        .get("include_completed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let quadrant_filter = args.get("quadrant").and_then(Value::as_str);
    let kind_filter = match args.get("kind").and_then(Value::as_str) {
        Some(k) => match parse_kind_str(k) {
            Ok(parsed) => Some(parsed),
            Err(e) => return tool_err(e),
        },
        None => None,
    };
    let parent_id_filter: Option<Option<&str>> = match args.get("parent_id") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => v.as_str().map(Some),
    };
    let date_from = args.get("date_from").and_then(Value::as_str);
    let date_to = args.get("date_to").and_then(Value::as_str);
    let query = args
        .get("query")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    let todos = match db.list_todos(include_completed) {
        Ok(list) => list,
        Err(e) => return tool_err(e.to_string()),
    };

    let filtered: Vec<Value> = todos
        .into_iter()
        .filter(|t| {
            if let Some(qf) = quadrant_filter {
                let q = match t.quadrant() {
                    Quadrant::Q1 => "Q1",
                    Quadrant::Q2 => "Q2",
                    Quadrant::Q3 => "Q3",
                    Quadrant::Q4 => "Q4",
                };
                if q != qf {
                    return false;
                }
            }
            if let Some(kf) = kind_filter {
                if t.kind != kf {
                    return false;
                }
            }
            if let Some(pf) = parent_id_filter {
                if t.parent_id.as_deref() != pf {
                    return false;
                }
            }
            if date_from.is_some() || date_to.is_some() {
                let Some((s, e)) = todo_local_date_range(t) else {
                    return false;
                };
                if let Some(from) = date_from {
                    if e.as_str() < from {
                        return false;
                    }
                }
                if let Some(to) = date_to {
                    if s.as_str() > to {
                        return false;
                    }
                }
            }
            if let Some(ref q) = query {
                let hay = format!("{} {}", t.title, t.notes).to_lowercase();
                if !hay.contains(q) {
                    return false;
                }
            }
            true
        })
        .map(|t| todo_to_json(&t))
        .collect();

    tool_ok(json!({
        "count": filtered.len(),
        "todos": filtered
    }))
}

fn build_today_agenda_value(db: &Arc<crate::db::Database>) -> Result<Value, DomainError> {
    let today = Local::now().format("%Y-%m-%d").to_string();
    let active = db.list_todos(false)?;
    let mut today_items = Vec::new();
    let mut overdue = Vec::new();
    let mut q1_items = Vec::new();

    for t in &active {
        if let Some((start_d, end_d)) = todo_local_date_range(t) {
            if start_d <= today && end_d >= today {
                today_items.push(todo_to_json(t));
            } else if end_d < today {
                overdue.push(todo_to_json(t));
            }
        }
        if t.quadrant() == Quadrant::Q1 {
            q1_items.push(todo_to_json(t));
        }
    }

    Ok(json!({
        "date": today,
        "today": today_items,
        "overdue": overdue,
        "q1_important_urgent": q1_items,
        "total_active": active.len()
    }))
}

fn handle_get_today_agenda(db: &Arc<crate::db::Database>) -> Value {
    match build_today_agenda_value(db) {
        Ok(v) => tool_ok(v),
        Err(e) => tool_err(e.to_string()),
    }
}

fn handle_create_todo(state: &PushAppState, args: Value) -> Value {
    let Some(title) = args.get("title").and_then(Value::as_str) else {
        return tool_err("title is required");
    };
    let notes = args
        .get("notes")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let link = args
        .get("link")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let kind = match args.get("kind").and_then(Value::as_str) {
        Some(k) => match parse_kind_str(k) {
            Ok(v) => v,
            Err(e) => return tool_err(e),
        },
        None => TodoKind::Task,
    };
    let important = args.get("important").and_then(Value::as_bool).unwrap_or(false);
    let urgent = args.get("urgent").and_then(Value::as_bool).unwrap_or(false);
    let schedule = match args.get("schedule") {
        None | Some(Value::Null) => Schedule::None,
        Some(sv) => match parse_schedule_value(sv) {
            Ok(s) => s,
            Err(e) => return tool_err(e),
        },
    };
    let recurrence = match args.get("recurrence") {
        None | Some(Value::Null) => None,
        Some(rv) => match serde_json::from_value::<RecurrenceRule>(rv.clone()) {
            Ok(r) => Some(r),
            Err(e) => return tool_err(format!("invalid recurrence: {e}")),
        },
    };
    let remind_before_minutes = match args.get("remind_before_minutes") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => match v.as_u64() {
            Some(m) if m <= u16::MAX as u64 => Some(Some(m as u16)),
            _ => return tool_err("remind_before_minutes must be one of 0, 5, 10, 15, 30, 60, or null"),
        },
    };

    let parent_id = args
        .get("parent_id")
        .and_then(Value::as_str)
        .map(str::to_string);

    let links = match args.get("links") {
        None | Some(Value::Null) => None,
        Some(lv) => match serde_json::from_value::<Vec<crate::domain::TodoLink>>(lv.clone()) {
            Ok(v) => Some(v),
            Err(e) => return tool_err(format!("invalid links: {e}")),
        },
    };

    let input = CreateTodoInput {
        parent_id,
        title: title.to_string(),
        notes,
        link,
        links,
        kind,
        important,
        urgent,
        schedule,
        recurrence,
        remind_before_minutes,
    };

    match state.db.create_todo(input) {
        Ok(todo) => {
            notify_changed(state);
            tool_ok(json!({ "todo": todo_to_json(&todo) }))
        }
        Err(e) => tool_err(e.to_string()),
    }
}

fn handle_update_todo(state: &PushAppState, args: Value) -> Value {
    let Some(id) = args.get("id").and_then(Value::as_str) else {
        return tool_err("id is required");
    };
    let kind = match args.get("kind").and_then(Value::as_str) {
        Some(k) => match parse_kind_str(k) {
            Ok(v) => Some(v),
            Err(e) => return tool_err(e),
        },
        None => None,
    };
    let schedule = match args.get("schedule") {
        None => None,
        Some(sv) => match parse_schedule_value(sv) {
            Ok(s) => Some(s),
            Err(e) => return tool_err(e),
        },
    };
    let recurrence = match args.get("recurrence") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(rv) => match serde_json::from_value::<RecurrenceRule>(rv.clone()) {
            Ok(r) => Some(Some(r)),
            Err(e) => return tool_err(format!("invalid recurrence: {e}")),
        },
    };
    let remind_before_minutes = match args.get("remind_before_minutes") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => match v.as_u64() {
            Some(m) if m <= u16::MAX as u64 => Some(Some(m as u16)),
            _ => return tool_err("remind_before_minutes must be one of 0, 5, 10, 15, 30, 60, or null"),
        },
    };

    let parent_id = match args.get("parent_id") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => match v.as_str() {
            Some(s) => Some(Some(s.to_string())),
            None => return tool_err("parent_id must be a string or null"),
        },
    };

    let links = match args.get("links") {
        None => None,
        Some(Value::Null) => Some(Vec::new()),
        Some(lv) => match serde_json::from_value::<Vec<crate::domain::TodoLink>>(lv.clone()) {
            Ok(v) => Some(v),
            Err(e) => return tool_err(format!("invalid links: {e}")),
        },
    };

    let input = UpdateTodoInput {
        id: id.to_string(),
        parent_id,
        title: args.get("title").and_then(Value::as_str).map(str::to_string),
        notes: args.get("notes").and_then(Value::as_str).map(str::to_string),
        link: args.get("link").and_then(Value::as_str).map(str::to_string),
        links,
        kind,
        important: args.get("important").and_then(Value::as_bool),
        urgent: args.get("urgent").and_then(Value::as_bool),
        schedule,
        recurrence,
        remind_before_minutes,
    };

    match state.db.update_todo(input) {
        Ok(todo) => {
            notify_changed(state);
            tool_ok(json!({ "todo": todo_to_json(&todo) }))
        }
        Err(e) => tool_err(e.to_string()),
    }
}

fn handle_complete_todo(state: &PushAppState, args: Value) -> Value {
    let Some(id) = args.get("id").and_then(Value::as_str) else {
        return tool_err("id is required");
    };
    let completed = args.get("completed").and_then(Value::as_bool).unwrap_or(true);
    match state.db.toggle_todo_complete(id, completed) {
        Ok(todo) => {
            notify_changed(state);
            tool_ok(json!({ "todo": todo_to_json(&todo) }))
        }
        Err(e) => tool_err(e.to_string()),
    }
}

fn handle_delete_todo(state: &PushAppState, args: Value) -> Value {
    let Some(id) = args.get("id").and_then(Value::as_str) else {
        return tool_err("id is required");
    };
    match state.db.delete_todo(id) {
        Ok(()) => {
            notify_changed(state);
            tool_ok(json!({ "deleted": true, "id": id }))
        }
        Err(e) => tool_err(e.to_string()),
    }
}

fn handle_push_external_items(state: &PushAppState, args: Value) -> Value {
    let Some(source_id) = args.get("source_id").and_then(Value::as_str) else {
        return tool_err("source_id is required");
    };
    let mode = args.get("mode").and_then(Value::as_str).unwrap_or("upsert");
    let items_val = args.get("items").cloned().unwrap_or_else(|| json!([]));
    let envelope: ItemsEnvelope = match serde_json::from_value(json!({ "items": items_val })) {
        Ok(e) => e,
        Err(e) => return tool_err(format!("invalid items payload: {e}")),
    };

    let source = match state.db.get_source(source_id) {
        Ok(s) => s,
        Err(e) => return tool_err(e.to_string()),
    };
    if source.source_type != SourceType::LocalPush {
        return tool_err("target source is not a local_push source");
    }

    let mut todos = Vec::with_capacity(envelope.items.len());
    for wire in envelope.items {
        match wire.into_external_todo() {
            Ok(t) => todos.push(t),
            Err(e) => return tool_err(e.to_string()),
        }
    }

    let default_important = source
        .config_json
        .get("default_important")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let default_urgent = source
        .config_json
        .get("default_urgent")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let payload = if mode == "snapshot" {
        SyncPayload::FullSnapshot(todos)
    } else {
        SyncPayload::UpsertOnly(todos)
    };

    match SyncEngine::apply_payload(
        &state.db,
        source_id,
        payload,
        default_important,
        default_urgent,
    ) {
        Ok(report) => {
            let _ = state.db.record_source_sync_status(source_id, true, None);
            notify_changed(state);
            tool_ok(json!(report))
        }
        Err(e) => tool_err(e.to_string()),
    }
}

fn read_resource(db: &Arc<crate::db::Database>, uri: &str) -> Result<String, String> {
    let val = match uri {
        "calendar://todos/today" => build_today_agenda_value(db).map_err(|e| e.to_string())?,
        "calendar://todos/active" => {
            let active: Vec<Value> = db
                .list_todos(false)
                .map_err(|e| e.to_string())?
                .iter()
                .map(todo_to_json)
                .collect();
            json!({ "count": active.len(), "todos": active })
        }
        "calendar://todos/quadrants" => {
            let active = db.list_todos(false).map_err(|e| e.to_string())?;
            let mut q1 = Vec::new();
            let mut q2 = Vec::new();
            let mut q3 = Vec::new();
            let mut q4 = Vec::new();
            for t in &active {
                match t.quadrant() {
                    Quadrant::Q1 => q1.push(todo_to_json(t)),
                    Quadrant::Q2 => q2.push(todo_to_json(t)),
                    Quadrant::Q3 => q3.push(todo_to_json(t)),
                    Quadrant::Q4 => q4.push(todo_to_json(t)),
                }
            }
            json!({
                "Q1_important_urgent": q1,
                "Q2_important_not_urgent": q2,
                "Q3_not_important_urgent": q3,
                "Q4_not_important_not_urgent": q4,
            })
        }
        other => return Err(format!("unknown resource uri: {other}")),
    };
    serde_json::to_string_pretty(&val).map_err(|e| e.to_string())
}

// Keep NaiveDate import used if we ever extend date parsing
#[allow(dead_code)]
fn _validate_date(s: &str) -> bool {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}
