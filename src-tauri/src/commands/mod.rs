use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::menu::{CheckMenuItem, MenuItem};
use tauri::{AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct TrayMenuState {
    pub show_item: MenuItem<Wry>,
    pub toggle_item: MenuItem<Wry>,
    pub settings_item: MenuItem<Wry>,
    pub autostart_item: CheckMenuItem<Wry>,
    pub quit_item: MenuItem<Wry>,
}

pub fn tray_labels(locale: &str) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
    if locale == "en-US" {
        (
            "Show Window",
            "Toggle Floating / Desktop",
            "Settings...",
            "Launch at Login",
            "Quit DesktopCalendar",
        )
    } else {
        (
            "显示主窗口",
            "切换浮起 / 嵌入桌面",
            "设置...",
            "开机自启",
            "退出 桌面日历",
        )
    }
}

pub fn sync_tray_menu_state(app: &AppHandle, settings: &AppSettings) {
    if let Some(tray_state) = app.try_state::<TrayMenuState>() {
        let (show_lbl, toggle_lbl, settings_lbl, autostart_lbl, quit_lbl) =
            tray_labels(&settings.window.locale);
        let _ = tray_state.show_item.set_text(show_lbl);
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

pub fn show_main_window(app: &AppHandle) -> Result<(), ApiError> {
    let db = app.state::<Arc<Database>>();
    apply_and_persist_window_mode(app, &db, WindowMode::Floating)?;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    Ok(())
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
    if let Some(v) = patch.font_family {
        let trimmed = v.trim();
        if is_valid_font_family(trimmed) {
            settings.window.font_family = trimmed.to_string();
        }
    }
    if let Some(sz) = patch.font_size {
        settings.window.font_size = sz.clamp(13, 19);
    }
    db.save_settings(&settings).map_err(ApiError::from)?;
    sync_tray_menu_state(&app, &settings);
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
    sync_tray_menu_state(&app, &settings);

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

fn parse_local_import_items(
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
pub async fn check_for_updates(
    http_client: State<'_, reqwest::Client>,
) -> Result<UpdateCheckResult, ApiError> {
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
