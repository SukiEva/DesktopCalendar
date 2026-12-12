use std::sync::Arc;

use chrono::Utc;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::db::Database;
use crate::domain::{
    ApiError, AppSettings, CreateSourceInput, CreateTodoInput, SourceView, Todo,
    UpdateSourceInput, UpdateTodoInput, WindowMode,
};
use crate::platform;
use crate::server::LocalPushServerManager;
use crate::sync::{SyncEngine, SyncReport};

#[derive(Clone, Serialize)]
struct TodosChangedPayload {
    reason: &'static str,
}

#[derive(Clone, Serialize)]
struct WindowModeChangedPayload {
    mode: WindowMode,
}

#[tauri::command]
pub fn list_todos(
    db: State<'_, Arc<Database>>,
    include_completed: Option<bool>,
) -> Result<Vec<Todo>, ApiError> {
    db.list_todos(include_completed.unwrap_or(true))
        .map_err(ApiError::from)
}

#[tauri::command]
pub fn create_todo(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    input: CreateTodoInput,
) -> Result<Todo, ApiError> {
    let todo = db.create_todo(input).map_err(ApiError::from)?;
    let _ = app.emit("todos:changed", TodosChangedPayload { reason: "crud" });
    Ok(todo)
}

#[tauri::command]
pub fn update_todo(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    input: UpdateTodoInput,
) -> Result<Todo, ApiError> {
    let todo = db.update_todo(input).map_err(ApiError::from)?;
    let _ = app.emit("todos:changed", TodosChangedPayload { reason: "crud" });
    Ok(todo)
}

#[tauri::command]
pub fn toggle_todo_complete(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    id: String,
    completed: bool,
) -> Result<Todo, ApiError> {
    let todo = db
        .toggle_todo_complete(&id, completed)
        .map_err(ApiError::from)?;
    let _ = app.emit("todos:changed", TodosChangedPayload { reason: "crud" });
    Ok(todo)
}

#[tauri::command]
pub fn delete_todo(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    id: String,
) -> Result<(), ApiError> {
    db.delete_todo(&id).map_err(ApiError::from)?;
    let _ = app.emit("todos:changed", TodosChangedPayload { reason: "crud" });
    Ok(())
}

#[tauri::command]
pub fn reorder_todos(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    ordered_ids: Vec<String>,
) -> Result<(), ApiError> {
    db.reorder_todos(&ordered_ids).map_err(ApiError::from)?;
    let _ = app.emit("todos:changed", TodosChangedPayload { reason: "reorder" });
    Ok(())
}

#[tauri::command]
pub fn get_settings(db: State<'_, Arc<Database>>) -> Result<AppSettings, ApiError> {
    db.get_settings().map_err(ApiError::from)
}

#[tauri::command]
pub fn set_window_mode(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    mode: WindowMode,
) -> Result<WindowMode, ApiError> {
    apply_and_persist_window_mode(&app, &db, mode)
}

#[tauri::command]
pub fn toggle_window_mode(app: AppHandle) -> Result<WindowMode, ApiError> {
    toggle_window_mode_internal(&app)
}

pub fn apply_and_persist_window_mode(
    app: &AppHandle,
    db: &Database,
    mode: WindowMode,
) -> Result<WindowMode, ApiError> {
    if let Some(window) = app.get_webview_window("main") {
        platform::apply_window_mode(&window, mode).map_err(|msg| ApiError {
            code: "WINDOW_ERROR".into(),
            message: msg,
        })?;
    }
    let mut settings = db.get_settings().map_err(ApiError::from)?;
    settings.window.mode = mode;
    db.save_settings(&settings).map_err(ApiError::from)?;
    let _ = app.emit("window:mode_changed", WindowModeChangedPayload { mode });
    Ok(mode)
}

pub fn toggle_window_mode_internal(app: &AppHandle) -> Result<WindowMode, ApiError> {
    let db = app.state::<Arc<Database>>();
    let current = db.get_settings().map_err(ApiError::from)?.window.mode;
    let next = match current {
        WindowMode::Desktop => WindowMode::Floating,
        WindowMode::Floating => WindowMode::Desktop,
    };
    apply_and_persist_window_mode(app, &db, next)
}

pub fn register_toggle_shortcut(app: &AppHandle, shortcut_str: &str) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let trimmed = shortcut_str.trim();
    if trimmed.is_empty() {
        return;
    }
    let _ = gs.on_shortcut(trimmed, |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            let _ = toggle_window_mode_internal(app);
        }
    });
}

#[tauri::command]
pub fn set_window_locked(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    locked: bool,
) -> Result<(), ApiError> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_resizable(!locked);
    }
    let mut settings = db.get_settings().map_err(ApiError::from)?;
    settings.window.locked = locked;
    db.save_settings(&settings).map_err(ApiError::from)?;
    Ok(())
}

#[tauri::command]
pub fn set_window_opacity(db: State<'_, Arc<Database>>, opacity: f64) -> Result<(), ApiError> {
    let mut settings = db.get_settings().map_err(ApiError::from)?;
    settings.window.opacity = opacity.clamp(0.2, 1.0);
    db.save_settings(&settings).map_err(ApiError::from)?;
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
pub struct WindowLayoutPatch {
    pub split_ratio: Option<f64>,
    pub left_collapsed: Option<bool>,
    pub right_collapsed: Option<bool>,
    pub left_tab: Option<String>,
    pub calendar_view: Option<String>,
    pub theme_mode: Option<String>,
    pub light_theme: Option<String>,
    pub dark_theme: Option<String>,
    pub locale: Option<String>,
}

fn is_valid_theme_id(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 32
        && v.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[tauri::command]
pub fn save_window_layout(
    db: State<'_, Arc<Database>>,
    patch: WindowLayoutPatch,
) -> Result<(), ApiError> {
    let mut settings = db.get_settings().map_err(ApiError::from)?;
    if let Some(r) = patch.split_ratio {
        settings.window.split_ratio = r.clamp(0.25, 0.75);
    }
    if let Some(v) = patch.left_collapsed {
        settings.window.left_collapsed = v;
    }
    if let Some(v) = patch.right_collapsed {
        settings.window.right_collapsed = v;
    }
    if let Some(v) = patch.left_tab {
        settings.window.left_tab = v;
    }
    if let Some(v) = patch.calendar_view {
        settings.window.calendar_view = v;
    }
    if let Some(v) = patch.theme_mode {
        if matches!(v.as_str(), "light" | "dark" | "system") {
            settings.window.theme_mode = v;
        }
    }
    if let Some(v) = patch.light_theme {
        if is_valid_theme_id(&v) {
            settings.window.light_theme = v;
        }
    }
    if let Some(v) = patch.dark_theme {
        if is_valid_theme_id(&v) {
            settings.window.dark_theme = v;
        }
    }
    if let Some(v) = patch.locale {
        if matches!(v.as_str(), "zh-CN" | "en-US") {
            settings.window.locale = v;
        }
    }
    db.save_settings(&settings).map_err(ApiError::from)?;
    Ok(())
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    push_mgr: State<'_, LocalPushServerManager>,
    settings: AppSettings,
) -> Result<AppSettings, ApiError> {
    db.save_settings(&settings).map_err(ApiError::from)?;
    push_mgr.reconfigure(app.clone(), &settings.local_push);

    let autostart = app.autolaunch();
    if settings.general.autostart {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }
    register_toggle_shortcut(&app, &settings.general.global_shortcut);

    Ok(settings)
}

#[tauri::command]
pub fn regenerate_push_token(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    push_mgr: State<'_, LocalPushServerManager>,
) -> Result<String, ApiError> {
    let mut settings = db.get_settings().map_err(ApiError::from)?;
    settings.local_push.token = uuid::Uuid::now_v7().simple().to_string();
    db.save_settings(&settings).map_err(ApiError::from)?;
    push_mgr.reconfigure(app, &settings.local_push);
    Ok(settings.local_push.token)
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), ApiError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(ApiError {
            code: "VALIDATION_ERROR".into(),
            message: "url cannot be empty".into(),
        });
    }
    crate::domain::validate_external_url(trimmed).map_err(ApiError::from)?;

    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(trimmed).status();

    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("cmd")
        .args(["/C", "start", "", trimmed])
        .status();

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let status = std::process::Command::new("xdg-open").arg(trimmed).status();

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(ApiError {
            code: "OPEN_URL_FAILED".into(),
            message: format!("failed to open url (exit {s})"),
        }),
        Err(e) => Err(ApiError {
            code: "OPEN_URL_FAILED".into(),
            message: e.to_string(),
        }),
    }
}

#[tauri::command]
pub fn list_sources(db: State<'_, Arc<Database>>) -> Result<Vec<SourceView>, ApiError> {
    db.list_sources().map_err(ApiError::from)
}

#[tauri::command]
pub fn create_source(
    db: State<'_, Arc<Database>>,
    input: CreateSourceInput,
) -> Result<SourceView, ApiError> {
    db.create_source(input).map_err(ApiError::from)
}

#[tauri::command]
pub fn update_source(
    db: State<'_, Arc<Database>>,
    input: UpdateSourceInput,
) -> Result<SourceView, ApiError> {
    db.update_source(input).map_err(ApiError::from)
}

#[tauri::command]
pub fn delete_source(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    id: String,
) -> Result<(), ApiError> {
    db.delete_source(&id).map_err(ApiError::from)?;
    let _ = app.emit("todos:changed", TodosChangedPayload { reason: "sync" });
    Ok(())
}

#[tauri::command]
pub async fn trigger_source_sync(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    http_client: State<'_, reqwest::Client>,
    id: String,
) -> Result<SyncReport, ApiError> {
    let _ = app.emit(
        "sources:sync_status",
        serde_json::json!({ "source_id": id, "status": "syncing" }),
    );
    match SyncEngine::sync_pull_source(&db, &id, http_client.inner().clone()).await {
        Ok(report) => {
            let _ = app.emit(
                "sources:sync_status",
                serde_json::json!({
                    "source_id": id,
                    "status": "ok",
                    "synced_at": report.synced_at
                }),
            );
            let _ = app.emit("todos:changed", TodosChangedPayload { reason: "sync" });
            Ok(report)
        }
        Err(err) => {
            let msg = err.to_string();
            let _ = app.emit(
                "sources:sync_status",
                serde_json::json!({
                    "source_id": id,
                    "status": "error",
                    "error": msg,
                    "synced_at": Utc::now().timestamp()
                }),
            );
            Err(ApiError {
                code: "SYNC_FAILED".into(),
                message: msg,
            })
        }
    }
}
