use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::menu::{CheckMenuItem, MenuItem};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow, Wry};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;

pub struct TrayMenuState {
    pub show_item: MenuItem<Wry>,
    pub hide_item: MenuItem<Wry>,
    pub toggle_item: MenuItem<Wry>,
    pub settings_item: MenuItem<Wry>,
    pub autostart_item: CheckMenuItem<Wry>,
    pub quit_item: MenuItem<Wry>,
}

pub fn tray_labels(
    locale: &str,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    if locale == "en-US" {
        (
            "Show Window",
            "Hide to Tray (Background)",
            "Toggle Pin to Desktop",
            "Settings...",
            "Launch at Login",
            "Quit DesktopCalendar",
        )
    } else {
        (
            "显示主窗口",
            "隐藏到托盘（后台运行）",
            "切换钉在桌面 / 普通窗口",
            "设置...",
            "开机自启",
            "退出 桌面日历",
        )
    }
}

pub fn sync_tray_menu_state(app: &AppHandle, settings: &AppSettings) {
    if let Some(tray_state) = app.try_state::<TrayMenuState>() {
        let (show_lbl, hide_lbl, toggle_lbl, settings_lbl, autostart_lbl, quit_lbl) =
            tray_labels(&settings.window.locale);
        let _ = tray_state.show_item.set_text(show_lbl);
        let _ = tray_state.hide_item.set_text(hide_lbl);
        let _ = tray_state.toggle_item.set_text(toggle_lbl);
        let _ = tray_state.settings_item.set_text(settings_lbl);
        let _ = tray_state.autostart_item.set_text(autostart_lbl);
        let _ = tray_state
            .autostart_item
            .set_checked(settings.general.autostart);
        let _ = tray_state.quit_item.set_text(quit_lbl);
    }
}

use crate::db::Database;
use crate::domain::{
    ApiError, AppSettings, CreateSourceInput, CreateTodoInput, Schedule, SourceView, Todo,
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
    crate::server::bump_data_version();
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
    crate::server::bump_data_version();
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
    crate::server::bump_data_version();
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
    crate::server::bump_data_version();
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
    crate::server::bump_data_version();
    let _ = app.emit("todos:changed", TodosChangedPayload { reason: "reorder" });
    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct RescheduleTodoItem {
    pub id: String,
    pub schedule: Schedule,
}

#[tauri::command]
pub fn reschedule_todos(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    items: Vec<RescheduleTodoItem>,
) -> Result<usize, ApiError> {
    let pairs: Vec<(String, Schedule)> = items.into_iter().map(|i| (i.id, i.schedule)).collect();
    let updated = db.reschedule_todos(&pairs).map_err(ApiError::from)?;
    if updated > 0 {
        crate::server::bump_data_version();
        let _ = app.emit("todos:changed", TodosChangedPayload { reason: "crud" });
    }
    Ok(updated)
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

pub fn is_valid_window_pos(x: i32, y: i32) -> bool {
    x > -25_000 && y > -25_000
}

pub fn restore_window_bounds(
    window: &WebviewWindow,
    x: Option<i32>,
    y: Option<i32>,
    width: u32,
    height: u32,
) -> Option<(i32, i32)> {
    let mut w = width.max(420);
    let mut h = height.max(420);
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    }

    let mut applied_pos: Option<(i32, i32)> = None;
    if let (Some(rx), Some(ry)) = (x, y) {
        if is_valid_window_pos(rx, ry) {
            let mut target_x = rx;
            let mut target_y = ry;
            if let Ok(monitors) = window.available_monitors() {
                let matched = monitors.iter().find(|m| {
                    let pos = m.position();
                    let sz = m.size();
                    target_x >= pos.x - (w as i32 / 2)
                        && target_x <= pos.x + sz.width as i32 - 80
                        && target_y >= pos.y - 20
                        && target_y <= pos.y + sz.height as i32 - 80
                });
                if let Some(m) = matched {
                    let sz = m.size();
                    w = w.min(sz.width.max(420));
                    h = h.min(sz.height.max(420));
                } else if let Ok(Some(primary)) = window.primary_monitor() {
                    let p = primary.position();
                    let sz = primary.size();
                    target_x = p.x + 60;
                    target_y = p.y + 60;
                    w = w.min(sz.width.max(420));
                    h = h.min(sz.height.max(420));
                }
            }
            // Move to target monitor first so mixed-DPI monitors apply the right scale before resizing
            let _ = window.set_position(PhysicalPosition::new(target_x, target_y));
            applied_pos = Some((target_x, target_y));
        }
    }
    let _ = window.set_size(PhysicalSize::new(w, h));
    applied_pos
}

pub fn apply_and_persist_window_mode(
    app: &AppHandle,
    db: &Database,
    mode: WindowMode,
) -> Result<WindowMode, ApiError> {
    let mut win_settings = db.get_window_settings().map_err(ApiError::from)?;
    let prev_mode = win_settings.mode;

    if let Some(window) = app.get_webview_window("main") {
        // Snapshot current desktop-pinned bounds before leaving Desktop mode
        if prev_mode == WindowMode::Desktop && mode != WindowMode::Desktop {
            if !window.is_minimized().unwrap_or(false) && !window.is_maximized().unwrap_or(false) {
                if let Ok(pos) = window.outer_position() {
                    if is_valid_window_pos(pos.x, pos.y) {
                        win_settings.desktop_x = Some(pos.x);
                        win_settings.desktop_y = Some(pos.y);
                    }
                }
                if let Ok(size) = window.outer_size() {
                    if size.width >= 420 && size.height >= 420 {
                        win_settings.desktop_width = Some(size.width);
                        win_settings.desktop_height = Some(size.height);
                    }
                }
            }
        }

        // When entering Desktop mode, restore the remembered desktop-pinned bounds
        let mut clamped_desktop_pos: Option<(i32, i32)> = None;
        if mode == WindowMode::Desktop && prev_mode != WindowMode::Desktop {
            let target_x = win_settings.desktop_x.or(win_settings.x);
            let target_y = win_settings.desktop_y.or(win_settings.y);
            let target_w = win_settings.desktop_width.unwrap_or(win_settings.width);
            let target_h = win_settings.desktop_height.unwrap_or(win_settings.height);
            clamped_desktop_pos =
                restore_window_bounds(&window, target_x, target_y, target_w, target_h);
        }

        platform::apply_window_mode(&window, mode).map_err(|msg| ApiError {
            code: "WINDOW_ERROR".into(),
            message: msg,
        })?;

        // Re-assert clamped position after mode switch on desktop in case OS Spaces shifted it
        if let Some((tx, ty)) = clamped_desktop_pos {
            let _ = window.set_position(PhysicalPosition::new(tx, ty));
        }
    }

    win_settings.mode = mode;
    db.save_window_settings(&win_settings)
        .map_err(ApiError::from)?;
    let _ = app.emit("window:mode_changed", WindowModeChangedPayload { mode });
    Ok(mode)
}

pub fn show_main_window(app: &AppHandle) -> Result<(), ApiError> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        platform::set_webview_low_memory(&window, false);
    }
    let db = app.state::<Arc<Database>>();
    apply_and_persist_window_mode(app, &db, WindowMode::Floating)?;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_focus();
    }
    Ok(())
}

pub fn hide_main_window(app: &AppHandle) -> Result<(), ApiError> {
    if let Some(window) = app.get_webview_window("main") {
        platform::on_window_hidden(&window);
        let _ = window.hide();
        platform::set_webview_low_memory(&window, true);
    }
    Ok(())
}

#[tauri::command]
pub fn hide_to_tray(app: AppHandle) -> Result<(), ApiError> {
    hide_main_window(&app)
}

pub fn handle_tray_left_click(app: &AppHandle) -> Result<(), ApiError> {
    let is_visible = app
        .get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    if !is_visible {
        return show_main_window(app);
    }

    let db = app.state::<Arc<Database>>();
    let start_minimized = db
        .get_settings()
        .map(|s| s.general.start_minimized_to_tray)
        .unwrap_or(false);

    if start_minimized {
        hide_main_window(app)
    } else {
        toggle_window_mode_internal(app).map(|_| ())
    }
}

pub fn toggle_autostart_from_tray(app: &AppHandle) -> Result<bool, ApiError> {
    let db = app.state::<Arc<Database>>();
    let mut settings = db.get_settings().map_err(ApiError::from)?;
    let next = !settings.general.autostart;
    let autostart = app.autolaunch();
    if next {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }
    settings.general.autostart = next;
    db.save_settings(&settings).map_err(ApiError::from)?;
    sync_tray_menu_state(app, &settings);
    let _ = app.emit("settings:changed", ());
    Ok(next)
}

pub fn toggle_window_mode_internal(app: &AppHandle) -> Result<WindowMode, ApiError> {
    let db = app.state::<Arc<Database>>();
    let current = db.get_settings().map_err(ApiError::from)?.window.mode;
    let next = match current {
        WindowMode::Desktop => WindowMode::Floating,
        WindowMode::Floating => WindowMode::Desktop,
    };
    if next == WindowMode::Floating {
        show_main_window(app)?;
        Ok(WindowMode::Floating)
    } else {
        apply_and_persist_window_mode(app, &db, next)
    }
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
    let mut win_settings = db.get_window_settings().map_err(ApiError::from)?;
    win_settings.locked = locked;
    db.save_window_settings(&win_settings)
        .map_err(ApiError::from)?;
    Ok(())
}

#[tauri::command]
pub fn set_window_opacity(db: State<'_, Arc<Database>>, opacity: f64) -> Result<(), ApiError> {
    let mut win_settings = db.get_window_settings().map_err(ApiError::from)?;
    win_settings.opacity = opacity.clamp(0.2, 1.0);
    db.save_window_settings(&win_settings)
        .map_err(ApiError::from)?;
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
    pub font_family: Option<String>,
    pub font_size: Option<u8>,
}

fn is_valid_theme_id(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 32
        && v.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_valid_font_family(v: &str) -> bool {
    let t = v.trim();
    !t.is_empty()
        && t.len() <= 128
        && !t
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\'' | ';' | '{' | '}' | '\\'))
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemFont {
    pub family: String,
    pub label: String,
}

static SYSTEM_FONTS_CACHE: OnceLock<Vec<SystemFont>> = OnceLock::new();

fn collect_system_fonts() -> Vec<SystemFont> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();

    // Keyed by lowercase primary family name -> (family, optional localized label)
    let mut map: BTreeMap<String, (String, Option<String>)> = BTreeMap::new();
    for face in db.faces() {
        if face.families.is_empty() {
            continue;
        }
        // Prefer an ASCII family name for reliable CSS font-family matching
        let primary = face
            .families
            .iter()
            .find(|(name, _)| !name.is_empty() && !name.starts_with('.') && name.is_ascii())
            .or_else(|| {
                face.families
                    .iter()
                    .find(|(name, _)| !name.is_empty() && !name.starts_with('.'))
            })
            .map(|(name, _)| name.trim().to_string());

        let Some(family) = primary else {
            continue;
        };
        if !is_valid_font_family(&family) {
            continue;
        }

        // Capture a localized (e.g. CJK) display alias if present and distinct
        let localized = face
            .families
            .iter()
            .find(|(name, _)| {
                let n = name.trim();
                !n.is_empty() && !n.starts_with('.') && !n.is_ascii() && n != family
            })
            .map(|(name, _)| name.trim().to_string());

        let key = family.to_ascii_lowercase();
        map.entry(key)
            .and_modify(|(_, existing_loc)| {
                if existing_loc.is_none() && localized.is_some() {
                    *existing_loc = localized.clone();
                }
            })
            .or_insert((family, localized));
    }

    map.into_values()
        .map(|(family, localized)| SystemFont {
            label: localized.unwrap_or_else(|| family.clone()),
            family,
        })
        .collect()
}

#[tauri::command]
pub async fn list_system_fonts() -> Result<Vec<SystemFont>, ApiError> {
    if let Some(cached) = SYSTEM_FONTS_CACHE.get() {
        return Ok(cached.clone());
    }
    let fonts = tokio::task::spawn_blocking(collect_system_fonts)
        .await
        .map_err(|e| ApiError {
            code: "FONT_ERROR".into(),
            message: e.to_string(),
        })?;
    let _ = SYSTEM_FONTS_CACHE.set(fonts.clone());
    Ok(fonts)
}

#[tauri::command]
pub fn save_window_layout(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    patch: WindowLayoutPatch,
) -> Result<(), ApiError> {
    let mut win_settings = db.get_window_settings().map_err(ApiError::from)?;
    let mut locale_changed = false;
    if let Some(r) = patch.split_ratio {
        win_settings.split_ratio = r.clamp(0.25, 0.75);
    }
    if let Some(v) = patch.left_collapsed {
        win_settings.left_collapsed = v;
    }
    if let Some(v) = patch.right_collapsed {
        win_settings.right_collapsed = v;
    }
    if let Some(v) = patch.left_tab {
        win_settings.left_tab = v;
    }
    if let Some(v) = patch.calendar_view {
        win_settings.calendar_view = v;
    }
    if let Some(v) = patch.theme_mode {
        if matches!(v.as_str(), "light" | "dark" | "system") {
            win_settings.theme_mode = v;
        }
    }
    if let Some(v) = patch.light_theme {
        if is_valid_theme_id(&v) {
            win_settings.light_theme = v;
        }
    }
    if let Some(v) = patch.dark_theme {
        if is_valid_theme_id(&v) {
            win_settings.dark_theme = v;
        }
    }
    if let Some(v) = patch.locale {
        if matches!(v.as_str(), "zh-CN" | "en-US") && win_settings.locale != v {
            win_settings.locale = v;
            locale_changed = true;
        }
    }
    if let Some(v) = patch.font_family {
        let trimmed = v.trim();
        if is_valid_font_family(trimmed) {
            win_settings.font_family = trimmed.to_string();
        }
    }
    if let Some(sz) = patch.font_size {
        win_settings.font_size = sz.clamp(13, 19);
    }
    db.save_window_settings(&win_settings)
        .map_err(ApiError::from)?;
    if locale_changed {
        if let Ok(settings) = db.get_settings() {
            sync_tray_menu_state(&app, &settings);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    push_mgr: State<'_, LocalPushServerManager>,
    mut settings: AppSettings,
) -> Result<AppSettings, ApiError> {
    settings.proxy.url = settings.proxy.url.trim().to_string();
    settings.ai.base_url = settings.ai.base_url.trim().to_string();
    settings.ai.api_key = settings.ai.api_key.trim().to_string();
    settings.ai.model = settings.ai.model.trim().to_string();
    crate::net::validate_proxy_settings(&settings.proxy).map_err(ApiError::from)?;
    crate::domain::validate_sync_rules(&settings.sync_rules).map_err(ApiError::from)?;
    db.save_settings(&settings).map_err(ApiError::from)?;
    push_mgr.reconfigure(app.clone(), &settings.local_push);

    let autostart = app.autolaunch();
    if settings.general.autostart {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }
    register_toggle_shortcut(&app, &settings.general.global_shortcut);
    sync_tray_menu_state(&app, &settings);

    Ok(settings)
}

fn build_chat_completions_url(base_url: &str) -> Result<String, ApiError> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err(ApiError {
            code: "INVALID_AI_URL".into(),
            message: "AI Base URL must start with http:// or https://".into(),
        });
    }
    if trimmed.ends_with("/chat/completions") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}/chat/completions"))
    }
}

async fn call_openai_chat(
    proxy: &crate::domain::ProxySettings,
    ai: &crate::domain::AiSettings,
    system_prompt: &str,
    user_prompt: &str,
    timeout_secs: u64,
) -> Result<String, ApiError> {
    let url = build_chat_completions_url(&ai.base_url)?;
    let model = ai.model.trim();
    if model.is_empty() {
        return Err(ApiError {
            code: "INVALID_AI_MODEL".into(),
            message: "AI model name cannot be empty".into(),
        });
    }

    let client = crate::net::build_http_client(
        proxy,
        crate::net::ProxyScope::Ai,
        std::time::Duration::from_secs(timeout_secs),
        false,
    )
    .map_err(|e| ApiError {
        code: "HTTP_CLIENT_ERROR".into(),
        message: e,
    })?;

    let mut req = client.post(&url).json(&serde_json::json!({
        "model": model,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ],
        "temperature": 0.4
    }));
    let api_key = ai.api_key.trim();
    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }

    let resp = req.send().await.map_err(|e| ApiError {
        code: "AI_REQUEST_FAILED".into(),
        message: e.to_string(),
    })?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| ApiError {
        code: "AI_READ_FAILED".into(),
        message: e.to_string(),
    })?;
    if !status.is_success() {
        let preview: String = text.chars().take(240).collect();
        return Err(ApiError {
            code: format!("AI_HTTP_{}", status.as_u16()),
            message: format!("HTTP {}: {}", status.as_u16(), preview),
        });
    }

    let parsed: serde_json::Value = serde_json::from_str(&text).map_err(|e| ApiError {
        code: "AI_PARSE_ERROR".into(),
        message: format!("Invalid JSON response: {e}"),
    })?;
    let content = parsed
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError {
            code: "AI_EMPTY_RESPONSE".into(),
            message: "AI returned an empty response".into(),
        })?;
    Ok(content.to_string())
}

pub(crate) async fn test_ai_connection_inner(
    db: &Database,
    ai: crate::domain::AiSettings,
) -> Result<String, ApiError> {
    let proxy = db.get_settings().map_err(ApiError::from)?.proxy;
    call_openai_chat(
        &proxy,
        &ai,
        "You are a concise assistant.",
        "Reply with OK.",
        20,
    )
    .await
}

#[tauri::command]
pub async fn test_ai_connection(
    db: State<'_, Arc<Database>>,
    ai: crate::domain::AiSettings,
) -> Result<String, ApiError> {
    test_ai_connection_inner(&db, ai).await
}

pub(crate) async fn generate_ai_report_inner(
    db: &Database,
    period: String,
    markdown_context: String,
    locale: String,
) -> Result<String, ApiError> {
    let settings = db.get_settings().map_err(ApiError::from)?;
    if settings.ai.base_url.trim().is_empty() || settings.ai.model.trim().is_empty() {
        return Err(ApiError {
            code: "AI_NOT_CONFIGURED".into(),
            message: "AI model is not configured yet".into(),
        });
    }

    let is_en = locale == "en-US";
    let is_weekly = period == "weekly";
    let default_system = match (is_weekly, is_en) {
        (true, true) => "You are a sharp work assistant. Rewrite the user's raw weekly task and meeting list into a concise, well-structured Markdown weekly report with sections: Completed Highlights, Key Meetings & Alignment, and Next Week's Focus. Keep facts accurate and do not invent items.",
        (false, true) => "You are a sharp work assistant. Rewrite the user's raw daily task and meeting list into a concise, well-structured Markdown daily report with sections: Done Today, Meetings & Syncs, and Next Steps. Keep facts accurate and do not invent items.",
        (true, false) => "你是一位高效简洁的职场助理。请根据用户提供的本周待办与会议原始清单，整理成一份条理清晰、专业凝练的 Markdown 周报，包含「本周完成」「重点会议与推进」「下周计划」三个板块。严格忠于原始内容，不要编造未出现的事项。",
        (false, false) => "你是一位高效简洁的职场助理。请根据用户提供的今日待办与会议原始清单，整理成一份条理清晰、专业凝练的 Markdown 日报，包含「今日完成」「会议与沟通」「后续跟进」三个板块。严格忠于原始内容，不要编造未出现的事项。",
    };
    let system_prompt = if settings.ai.report_prompt.trim().is_empty() {
        default_system.to_string()
    } else {
        settings.ai.report_prompt.trim().to_string()
    };

    call_openai_chat(&settings.proxy, &settings.ai, &system_prompt, &markdown_context, 60).await
}

#[tauri::command]
pub async fn generate_ai_report(
    db: State<'_, Arc<Database>>,
    period: String,
    markdown_context: String,
    locale: String,
) -> Result<String, ApiError> {
    generate_ai_report_inner(&db, period, markdown_context, locale).await
}

#[tauri::command]
pub fn export_backup_json(db: State<'_, Arc<Database>>) -> Result<String, ApiError> {
    db.export_backup_json().map_err(ApiError::from)
}

#[tauri::command]
pub fn restore_backup_json(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    push_mgr: State<'_, LocalPushServerManager>,
    raw_json: String,
) -> Result<crate::db::RestoreBackupReport, ApiError> {
    let report = db.restore_backup_json(&raw_json).map_err(ApiError::from)?;
    if let Ok(settings) = db.get_settings() {
        push_mgr.reconfigure(app.clone(), &settings.local_push);
        register_toggle_shortcut(&app, &settings.general.global_shortcut);
        sync_tray_menu_state(&app, &settings);
    }
    let _ = app.emit("todos:changed", serde_json::json!({ "reason": "restore_backup" }));
    let _ = app.emit("settings:changed", ());
    Ok(report)
}

#[tauri::command]
pub fn apply_sync_rules_to_existing(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
) -> Result<crate::sync::ApplySyncRulesReport, ApiError> {
    let report = SyncEngine::apply_rules_to_existing(&db).map_err(ApiError::from)?;
    if report.updated > 0 {
        let _ = app.emit(
            "todos:changed",
            serde_json::json!({ "reason": "sync_rules" }),
        );
    }
    Ok(report)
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
pub async fn open_external_url(url: String) -> Result<(), ApiError> {
    let trimmed = url.trim().to_string();
    if trimmed.is_empty() {
        return Err(ApiError {
            code: "VALIDATION_ERROR".into(),
            message: "url cannot be empty".into(),
        });
    }
    crate::domain::validate_external_url(&trimmed).map_err(ApiError::from)?;

    tokio::task::spawn_blocking(move || crate::platform::open_external_url(&trimmed))
        .await
        .map_err(|e| ApiError {
            code: "OPEN_URL_FAILED".into(),
            message: e.to_string(),
        })?
        .map_err(|msg| ApiError {
            code: "OPEN_URL_FAILED".into(),
            message: msg,
        })
}

#[tauri::command]
pub fn send_test_notification(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
) -> Result<(), ApiError> {
    crate::platform::ensure_notification_aumid(
        &app.config().identifier,
        app.config()
            .product_name
            .as_deref()
            .unwrap_or("DesktopCalendar"),
    );
    let is_en = db
        .get_settings()
        .map(|s| s.window.locale == "en-US")
        .unwrap_or(false);
    let (title, body) = if is_en {
        (
            "Test Reminder",
            "Notifications are working! You'll see reminders like this before meetings.",
        )
    } else {
        (
            "测试提醒",
            "通知提醒工作正常！会议或待办临近时将按此方式提醒你。",
        )
    };
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| ApiError {
            code: "NOTIFICATION_FAILED".into(),
            message: e.to_string(),
        })?;
    let _ = app.emit(
        "reminder:triggered",
        serde_json::json!({
            "id": format!("test-{}", Utc::now().timestamp_millis()),
            "title": title,
            "body": body,
            "link": "",
            "kind": "meeting",
        }),
    );
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct PlatformCapabilities {
    pub os: &'static str,
    pub outlook_local_available: bool,
}

#[tauri::command]
pub fn get_platform_capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        os: std::env::consts::OS,
        outlook_local_available: crate::sync::outlook_local::is_classic_outlook_available(),
    }
}

fn mask_plugin_source_view(
    mut src: SourceView,
    registry: &crate::plugins::registry::PluginRegistry,
) -> SourceView {
    if src.source_type == crate::domain::SourceType::Plugin {
        let plugin_id = src
            .config_json
            .get("plugin_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let manifest = registry.get(plugin_id).map(|p| p.manifest);
        src.config_json =
            crate::plugins::redactor::mask_source_config(manifest.as_ref(), &src.config_json);
    }
    src
}

#[tauri::command]
pub fn list_sources(
    db: State<'_, Arc<Database>>,
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
) -> Result<Vec<SourceView>, ApiError> {
    let sources = db.list_sources().map_err(ApiError::from)?;
    Ok(sources
        .into_iter()
        .map(|s| mask_plugin_source_view(s, &registry))
        .collect())
}

fn validate_source_config(
    source_type: crate::domain::SourceType,
    config_json: &serde_json::Value,
) -> Result<(), ApiError> {
    if source_type == crate::domain::SourceType::OutlookLocal {
        if let Some(pattern) = config_json.get("body_link_regex").and_then(|v| v.as_str()) {
            crate::sync::outlook_local::compile_body_link_regex(pattern)
                .map_err(|msg| ApiError::from(crate::domain::DomainError::Validation(msg)))?;
        }
        if let Some(rules_val) = config_json.get("body_link_rules") {
            let rules: Vec<crate::sync::outlook_local::BodyLinkRule> =
                serde_json::from_value(rules_val.clone()).map_err(|e| {
                    ApiError::from(crate::domain::DomainError::Validation(format!(
                        "Invalid body_link_rules: {e}"
                    )))
                })?;
            crate::sync::outlook_local::compile_body_link_rules(&rules, "")
                .map_err(|msg| ApiError::from(crate::domain::DomainError::Validation(msg)))?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn create_source(
    db: State<'_, Arc<Database>>,
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
    input: CreateSourceInput,
) -> Result<SourceView, ApiError> {
    validate_source_config(input.source_type, &input.config_json)?;
    let created = db.create_source(input).map_err(ApiError::from)?;
    Ok(mask_plugin_source_view(created, &registry))
}

#[tauri::command]
pub fn update_source(
    db: State<'_, Arc<Database>>,
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
    mut input: UpdateSourceInput,
) -> Result<SourceView, ApiError> {
    if let Some(ref incoming_cfg) = input.config_json {
        if let Ok(existing) = db.get_source(&input.id) {
            validate_source_config(existing.source_type, incoming_cfg)?;
            if existing.source_type == crate::domain::SourceType::Plugin {
                let plugin_id = incoming_cfg
                    .get("plugin_id")
                    .or_else(|| existing.config_json.get("plugin_id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let manifest = registry.get(plugin_id).map(|p| p.manifest);
                let merged = crate::plugins::redactor::merge_secret_updates(
                    manifest.as_ref(),
                    &existing.config_json,
                    incoming_cfg,
                );
                input.config_json = Some(merged);
            }
        }
    }
    let updated = db.update_source(input).map_err(ApiError::from)?;
    Ok(mask_plugin_source_view(updated, &registry))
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
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
    id: String,
) -> Result<SyncReport, ApiError> {
    let _ = app.emit(
        "sources:sync_status",
        serde_json::json!({ "source_id": id, "status": "syncing" }),
    );
    let source_type = db
        .get_source(&id)
        .map_err(ApiError::from)?
        .source_type;
    let sync_res = if source_type == crate::domain::SourceType::Plugin {
        crate::plugins::provider::sync_plugin_source(&db, &registry, &id).await
    } else {
        let proxy_settings = db.get_settings().map(|s| s.proxy).unwrap_or_default();
        let http_client = crate::net::build_http_client(
            &proxy_settings,
            crate::net::ProxyScope::Feeds,
            std::time::Duration::from_secs(20),
            false,
        )
        .map_err(|msg| ApiError {
            code: "SYNC_FAILED".into(),
            message: msg,
        })?;
        SyncEngine::sync_pull_source(&db, &id, http_client).await
    };
    match sync_res {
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

pub(crate) fn build_plugin_list_response(
    db: &Database,
    registry: &crate::plugins::registry::PluginRegistry,
) -> crate::plugins::PluginListResponse {
    let sources = db.list_sources().unwrap_or_default();
    let mut counts = std::collections::HashMap::<String, usize>::new();
    for src in sources {
        if src.source_type == crate::domain::SourceType::Plugin {
            if let Some(pid) = src.config_json.get("plugin_id").and_then(|v| v.as_str()) {
                *counts.entry(pid.to_string()).or_insert(0) += 1;
            }
        }
    }
    let plugins = registry
        .list_installed()
        .into_iter()
        .map(|p| {
            let source_count = counts.get(&p.manifest.id).copied().unwrap_or(0);
            let wildcard_network = p
                .manifest
                .permissions
                .network
                .iter()
                .any(|pat| pat.trim() == "*");
            crate::plugins::PluginSummary {
                manifest: p.manifest,
                source_count,
                wildcard_network,
            }
        })
        .collect();
    crate::plugins::PluginListResponse {
        plugins,
        errors: registry.list_errors(),
        plugins_dir: registry.plugins_dir().to_string_lossy().into_owned(),
    }
}

#[tauri::command]
pub fn list_plugins(
    db: State<'_, Arc<Database>>,
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
) -> Result<crate::plugins::PluginListResponse, ApiError> {
    Ok(build_plugin_list_response(&db, &registry))
}

#[tauri::command]
pub fn reload_plugins(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
) -> Result<crate::plugins::PluginListResponse, ApiError> {
    registry.reload();
    let resp = build_plugin_list_response(&db, &registry);
    let _ = app.emit("plugins:changed", serde_json::json!({ "reason": "reload" }));
    Ok(resp)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPackageInput {
    pub path: Option<String>,
    pub zip_bytes: Option<Vec<u8>>,
}

#[tauri::command]
pub fn inspect_plugin_package(
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
    input: PluginPackageInput,
) -> Result<crate::plugins::installer::PluginInspectResult, ApiError> {
    let res = if let Some(bytes) = input.zip_bytes {
        crate::plugins::installer::inspect_zip_bytes(&bytes, &registry)
    } else if let Some(path) = input.path {
        crate::plugins::installer::inspect_package(std::path::Path::new(path.trim()), &registry)
    } else {
        Err("either path or zipBytes must be provided".into())
    };
    res.map_err(|message| ApiError {
        code: "PLUGIN_INSPECT_FAILED".into(),
        message,
    })
}

#[tauri::command]
pub fn install_plugin_package(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
    input: PluginPackageInput,
) -> Result<crate::plugins::PluginListResponse, ApiError> {
    let res = if let Some(bytes) = input.zip_bytes {
        crate::plugins::installer::install_zip_bytes(&bytes, &registry)
    } else if let Some(path) = input.path {
        crate::plugins::installer::install_package(std::path::Path::new(path.trim()), &registry)
    } else {
        Err("either path or zipBytes must be provided".into())
    };
    res.map_err(|message| ApiError {
        code: "PLUGIN_INSTALL_FAILED".into(),
        message,
    })?;
    let _ = app.emit("plugins:changed", serde_json::json!({ "reason": "install" }));
    Ok(build_plugin_list_response(&db, &registry))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallPluginInput {
    pub plugin_id: String,
    #[serde(default)]
    pub delete_sources: bool,
}

#[tauri::command]
pub fn uninstall_plugin(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
    input: UninstallPluginInput,
) -> Result<crate::plugins::PluginListResponse, ApiError> {
    crate::plugins::installer::uninstall_plugin(&input.plugin_id, &registry).map_err(
        |message| ApiError {
            code: "PLUGIN_UNINSTALL_FAILED".into(),
            message,
        },
    )?;

    if let Ok(sources) = db.list_sources() {
        let mut deleted_any = false;
        for src in sources {
            if src.source_type == crate::domain::SourceType::Plugin {
                let pid = src
                    .config_json
                    .get("plugin_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if pid == input.plugin_id {
                    if input.delete_sources {
                        let _ = db.delete_source(&src.id);
                        deleted_any = true;
                    } else {
                        let missing_err =
                            crate::plugins::provider::format_plugin_missing_error(&input.plugin_id);
                        let _ = db.record_source_sync_status(&src.id, false, Some(&missing_err));
                    }
                }
            }
        }
        if deleted_any {
            let _ = app.emit("todos:changed", TodosChangedPayload { reason: "sync" });
        }
    }

    let _ = app.emit("plugins:changed", serde_json::json!({ "reason": "uninstall" }));
    Ok(build_plugin_list_response(&db, &registry))
}

#[tauri::command]
pub fn open_plugins_dir(
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
) -> Result<(), ApiError> {
    let dir = registry.plugins_dir();
    let _ = std::fs::create_dir_all(dir);

    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(dir).status();

    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("explorer").arg(dir).status();

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let status = std::process::Command::new("xdg-open").arg(dir).status();

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => Ok(()), // explorer on Windows can exit 1 even when folder opened
        Err(e) => Err(ApiError {
            code: "OPEN_DIR_FAILED".into(),
            message: e.to_string(),
        }),
    }
}

fn resolve_pecofence_plugin_dir(app: &AppHandle) -> Option<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("pecofence-plugin"));
        }
    }
    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("pecofence-plugin"));
        candidates.push(res_dir.join("dist-pecofence"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("dist-pecofence"));
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.join("dist-pecofence"));
        }
    }
    candidates
        .into_iter()
        .find(|p| p.join("plugin.json").exists())
}

#[tauri::command]
pub fn open_pecofence_plugin_dir(app: AppHandle) -> Result<String, ApiError> {
    let dir = resolve_pecofence_plugin_dir(&app).ok_or_else(|| ApiError {
        code: "PECOFENCE_PLUGIN_NOT_FOUND".into(),
        message: "PecoFence plugin folder not found. Run `pnpm build:pecofence` or use the Windows release package.".into(),
    })?;

    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(&dir).status();

    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("explorer").arg(&dir).status();

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let status = std::process::Command::new("xdg-open").arg(&dir).status();

    match status {
        Ok(_) => Ok(dir.to_string_lossy().to_string()),
        Err(e) => Err(ApiError {
            code: "OPEN_DIR_FAILED".into(),
            message: e.to_string(),
        }),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestPluginSourceInput {
    pub plugin_id: String,
    pub source_id: Option<String>,
    #[serde(default)]
    pub plugin_config: serde_json::Value,
    #[serde(default = "default_test_past_days")]
    pub window_past_days: i64,
    #[serde(default = "default_test_future_days")]
    pub window_future_days: i64,
    #[serde(default)]
    pub allow_insecure_tls: bool,
}

fn default_test_past_days() -> i64 {
    7
}
fn default_test_future_days() -> i64 {
    30
}

#[tauri::command]
pub async fn test_plugin_source(
    db: State<'_, Arc<Database>>,
    registry: State<'_, Arc<crate::plugins::registry::PluginRegistry>>,
    input: TestPluginSourceInput,
) -> Result<crate::plugins::runtime::PluginTestRunOutput, ApiError> {
    crate::plugins::provider::test_plugin_source_config(
        &db,
        &registry,
        &input.plugin_id,
        input.source_id.as_deref(),
        input.plugin_config,
        input.window_past_days,
        input.window_future_days,
        input.allow_insecure_tls,
    )
    .await
    .map_err(|message| ApiError {
        code: "PLUGIN_TEST_FAILED".into(),
        message,
    })
}

#[tauri::command]
pub fn get_plugin_source_logs(
    db: State<'_, Arc<Database>>,
    source_id: String,
) -> Result<Vec<crate::plugins::PluginLogEntry>, ApiError> {
    let val = db.get_plugin_sync_logs(&source_id).map_err(ApiError::from)?;
    Ok(serde_json::from_value(val).unwrap_or_default())
}

#[derive(Debug, Deserialize)]
pub struct ImportLocalFileInput {
    pub name: String,
    pub format: String,
    pub content: String,
    #[serde(default)]
    pub show_in_todos: bool,
}

#[derive(Debug, Deserialize)]
struct JsonItemsEnvelope {
    items: Vec<crate::sync::ExternalTodo>,
}

pub(crate) fn parse_local_import_items(
    format: &str,
    content: &str,
    now: i64,
) -> Result<Vec<crate::sync::ExternalTodo>, ApiError> {
    match format.to_lowercase().as_str() {
        "ics" => {
            let window_start = now - 365 * 86_400;
            let window_end = now + 365 * 86_400;
            Ok(crate::sync::ics::parse_ics_to_todos(
                content,
                window_start,
                window_end,
            ))
        }
        "hol" => Ok(crate::sync::hol::parse_hol_to_todos(content)),
        "json" => {
            if let Ok(env) = serde_json::from_str::<JsonItemsEnvelope>(content) {
                return Ok(env.items);
            }
            if let Ok(list) = serde_json::from_str::<Vec<crate::sync::ExternalTodo>>(content) {
                return Ok(list);
            }
            Err(ApiError {
                code: "PARSE_ERROR".into(),
                message: "invalid JSON format: expected {\"items\": [...]} or [...]".into(),
            })
        }
        _ => Err(ApiError {
            code: "VALIDATION_ERROR".into(),
            message: "unsupported file format (use .ics, .hol, or .json)".into(),
        }),
    }
}

#[tauri::command]
pub fn import_local_file(
    app: AppHandle,
    db: State<'_, Arc<Database>>,
    input: ImportLocalFileInput,
) -> Result<SyncReport, ApiError> {
    let trimmed_name = input.name.trim();
    if trimmed_name.is_empty() {
        return Err(ApiError {
            code: "VALIDATION_ERROR".into(),
            message: "file name cannot be empty".into(),
        });
    }

    let now = Utc::now().timestamp();
    let items = parse_local_import_items(&input.format, &input.content, now)?;
    let source_type = if input.format.eq_ignore_ascii_case("json") {
        crate::domain::SourceType::HttpPull
    } else {
        crate::domain::SourceType::Ics
    };

    let source = db
        .create_source(CreateSourceInput {
            name: trimmed_name.to_string(),
            source_type,
            enabled: false,
            config_json: serde_json::json!({
                "local_import": true,
                "format": input.format.to_lowercase(),
                "show_in_todos": input.show_in_todos,
                "default_important": false,
                "default_urgent": false,
            }),
        })
        .map_err(ApiError::from)?;

    let report = SyncEngine::apply_payload(
        &db,
        &source.id,
        crate::sync::SyncPayload::UpsertOnly(items),
        false,
        false,
    )
    .map_err(|e| ApiError {
        code: "IMPORT_FAILED".into(),
        message: e.to_string(),
    })?;

    let _ = db.record_source_sync_status(&source.id, true, None);
    let _ = app.emit("todos:changed", TodosChangedPayload { reason: "sync" });
    Ok(report)
}

const GITHUB_REPO_OWNER: &str = "SukiEva";
const GITHUB_REPO_NAME: &str = "DesktopCalendar";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub release_notes: String,
    pub published_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubLatestRelease {
    tag_name: String,
    html_url: Option<String>,
    body: Option<String>,
    published_at: Option<String>,
}

fn parse_semver_tuple(raw: &str) -> (u64, u64, u64) {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next().unwrap_or(cleaned);
    let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn is_newer_version(current: &str, latest: &str) -> bool {
    parse_semver_tuple(latest) > parse_semver_tuple(current)
}

#[tauri::command]
pub(crate) async fn check_for_updates_inner(db: &Database) -> Result<UpdateCheckResult, ApiError> {
    let proxy_settings = db.get_settings().map(|s| s.proxy).unwrap_or_default();
    let http_client = crate::net::build_http_client(
        &proxy_settings,
        crate::net::ProxyScope::Updates,
        std::time::Duration::from_secs(20),
        false,
    )
    .map_err(|msg| ApiError {
        code: "UPDATE_CHECK_FAILED".into(),
        message: msg,
    })?;
    let current = env!("CARGO_PKG_VERSION").to_string();
    let releases_page = format!("https://github.com/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}/releases");
    let api_url = format!(
        "https://api.github.com/repos/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}/releases/latest"
    );

    let resp = http_client
        .get(&api_url)
        .header("User-Agent", format!("DesktopCalendar/{current}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| ApiError {
            code: "UPDATE_CHECK_FAILED".into(),
            message: e.to_string(),
        })?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(UpdateCheckResult {
            current_version: current.clone(),
            latest_version: current,
            has_update: false,
            release_url: releases_page,
            release_notes: String::new(),
            published_at: None,
        });
    }

    // Fallback to GitHub web redirect when unauthenticated API rate limit is hit (403/429)
    if resp.status() == reqwest::StatusCode::FORBIDDEN
        || resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        let web_latest = format!("{releases_page}/latest");
        let web_resp = http_client
            .get(&web_latest)
            .header("User-Agent", format!("DesktopCalendar/{current}"))
            .send()
            .await
            .map_err(|e| ApiError {
                code: "UPDATE_CHECK_FAILED".into(),
                message: e.to_string(),
            })?;

        if web_resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(UpdateCheckResult {
                current_version: current.clone(),
                latest_version: current,
                has_update: false,
                release_url: releases_page,
                release_notes: String::new(),
                published_at: None,
            });
        }

        let final_url = web_resp.url().to_string();
        if let Some(tag) = final_url.rsplit("/releases/tag/").next() {
            if !tag.is_empty() && final_url.contains("/releases/tag/") {
                let latest = tag.trim().trim_start_matches(['v', 'V']).to_string();
                return Ok(UpdateCheckResult {
                    has_update: is_newer_version(&current, &latest),
                    current_version: current,
                    latest_version: latest,
                    release_url: final_url,
                    release_notes: String::new(),
                    published_at: None,
                });
            }
        }
    }

    if !resp.status().is_success() {
        return Err(ApiError {
            code: "UPDATE_CHECK_FAILED".into(),
            message: format!("GitHub API returned HTTP {}", resp.status().as_u16()),
        });
    }

    let release: GithubLatestRelease = resp.json().await.map_err(|e| ApiError {
        code: "UPDATE_CHECK_FAILED".into(),
        message: e.to_string(),
    })?;

    let latest = release.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    let has_update = is_newer_version(&current, &latest);

    Ok(UpdateCheckResult {
        current_version: current,
        latest_version: latest,
        has_update,
        release_url: release.html_url.unwrap_or(releases_page),
        release_notes: release.body.unwrap_or_default().trim().to_string(),
        published_at: release.published_at,
    })
}

#[tauri::command]
pub async fn check_for_updates(
    db: State<'_, Arc<Database>>,
) -> Result<UpdateCheckResult, ApiError> {
    check_for_updates_inner(&db).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.9.9", "1.0.0"));
        assert!(!is_newer_version("0.1.0", "v0.1.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(is_newer_version("0.1.0", "v0.2.0-beta.1"));
    }
}
