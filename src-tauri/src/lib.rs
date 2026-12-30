pub mod commands;
pub mod db;
pub mod domain;
pub mod net;
pub mod platform;
pub mod plugins;
pub mod server;
pub mod sync;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, PhysicalPosition, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::db::Database;
use crate::domain::{SourceType, TodoKind};
use crate::server::LocalPushServerManager;
use crate::sync::SyncEngine;

fn resolve_data_dir(app: &tauri::App) -> std::path::PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            if exe_dir.join("portable.flag").exists() {
                return exe_dir.join("data");
            }
        }
    }
    app.path()
        .app_data_dir()
        .expect("failed to resolve app data dir")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Keep background thread pool lean for an always-on desktop widget
    let _tokio_rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(4)
        .enable_all()
        .build()
        .ok();
    if let Some(ref rt) = _tokio_rt {
        tauri::async_runtime::set(rt.handle().clone());
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = commands::show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data_dir = resolve_data_dir(app);
            platform::ensure_notification_aumid(
                &app.config().identifier,
                app.config()
                    .product_name
                    .as_deref()
                    .unwrap_or("DesktopCalendar"),
            );
            let db = Arc::new(
                Database::open(&data_dir.join("data.db"))
                    .expect("failed to initialize sqlite database"),
            );

            let settings = db.get_settings().unwrap_or_default();
            let now = Utc::now().timestamp();
            let _ = db.auto_complete_ended_meetings(now);
            let _ = db.silence_missed_reminders(now);

            let push_mgr = LocalPushServerManager::new();
            let plugin_registry = Arc::new(plugins::registry::PluginRegistry::new(
                data_dir.join("plugins"),
            ));

            app.manage(db);
            app.manage(plugin_registry);
            push_mgr.reconfigure(app.handle().clone(), &settings.local_push);
            app.manage(push_mgr);

            if let Some(window) = app.get_webview_window("main") {
                // Restore saved size & position (prefer desktop-pinned bounds when launching in Desktop mode)
                let (init_x, init_y, init_w, init_h) = match settings.window.mode {
                    crate::domain::WindowMode::Desktop => (
                        settings.window.desktop_x.or(settings.window.x),
                        settings.window.desktop_y.or(settings.window.y),
                        settings.window.desktop_width.unwrap_or(settings.window.width),
                        settings.window.desktop_height.unwrap_or(settings.window.height),
                    ),
                    crate::domain::WindowMode::Floating => (
                        settings.window.x,
                        settings.window.y,
                        settings.window.width,
                        settings.window.height,
                    ),
                };
                let clamped_pos =
                    commands::restore_window_bounds(&window, init_x, init_y, init_w, init_h);

                let _ = platform::apply_window_mode(&window, settings.window.mode);
                if settings.window.mode == crate::domain::WindowMode::Desktop {
                    if let Some((tx, ty)) = clamped_pos {
                        let _ = window.set_position(PhysicalPosition::new(tx, ty));
                    }
                }
                let _ = window.set_resizable(!settings.window.locked);
                let start_hidden = settings.general.start_minimized_to_tray
                    || std::env::args().any(|a| a == "--minimized" || a == "--headless");
                if start_hidden {
                    let _ = window.hide();
                    platform::set_webview_low_memory(&window, true);
                } else if settings.window.mode == crate::domain::WindowMode::Desktop {
                    platform::set_webview_low_memory(&window, true);
                }

                // Persist moved/resized bounds with 350ms debounce to avoid high-frequency SQLite writes during drags
                #[derive(Default)]
                struct PendingBounds {
                    pos: Option<(i32, i32)>,
                    size: Option<(u32, u32)>,
                }
                let pending_bounds = Arc::new(Mutex::new(PendingBounds::default()));
                let bounds_notify = Arc::new(tokio::sync::Notify::new());

                {
                    let win_handle = app.handle().clone();
                    let pending = pending_bounds.clone();
                    let notify = bounds_notify.clone();
                    tauri::async_runtime::spawn(async move {
                        loop {
                            notify.notified().await;
                            // Coalesce rapid events until 350ms of quiet
                            loop {
                                tokio::select! {
                                    _ = notify.notified() => continue,
                                    _ = tokio::time::sleep(Duration::from_millis(350)) => break,
                                }
                            }
                            let (pos_opt, size_opt) = {
                                let mut guard = pending.lock().expect("pending bounds mutex poisoned");
                                (guard.pos.take(), guard.size.take())
                            };
                            if pos_opt.is_none() && size_opt.is_none() {
                                continue;
                            }
                            let db = win_handle.state::<Arc<Database>>();
                            if let Ok(mut ws) = db.get_window_settings() {
                                let is_desktop = ws.mode == crate::domain::WindowMode::Desktop;
                                if let Some((x, y)) = pos_opt {
                                    ws.x = Some(x);
                                    ws.y = Some(y);
                                    if is_desktop {
                                        ws.desktop_x = Some(x);
                                        ws.desktop_y = Some(y);
                                    }
                                }
                                if let Some((w, h)) = size_opt {
                                    ws.width = w;
                                    ws.height = h;
                                    if is_desktop {
                                        ws.desktop_width = Some(w);
                                        ws.desktop_height = Some(h);
                                    }
                                }
                                let _ = db.save_window_settings(&ws);
                            }
                        }
                    });
                }

                let tracked_window = window.clone();
                window.on_window_event(move |event| match event {
                    WindowEvent::Moved(pos) => {
                        if !commands::is_valid_window_pos(pos.x, pos.y)
                            || tracked_window.is_minimized().unwrap_or(false)
                            || tracked_window.is_maximized().unwrap_or(false)
                        {
                            return;
                        }
                        if let Ok(mut guard) = pending_bounds.lock() {
                            guard.pos = Some((pos.x, pos.y));
                        }
                        bounds_notify.notify_one();
                    }
                    WindowEvent::Resized(size) => {
                        if size.width >= 420
                            && size.height >= 420
                            && !tracked_window.is_minimized().unwrap_or(false)
                            && !tracked_window.is_maximized().unwrap_or(false)
                        {
                            if let Ok(mut guard) = pending_bounds.lock() {
                                guard.size = Some((size.width, size.height));
                            }
                            bounds_notify.notify_one();
                        }
                    }
                    WindowEvent::Focused(focused) => {
                        platform::set_webview_low_memory(&tracked_window, !focused);
                    }
                    _ => {}
                });
            }

            // System tray icon & menu
            let (show_lbl, hide_lbl, toggle_lbl, settings_lbl, autostart_lbl, quit_lbl) =
                commands::tray_labels(&settings.window.locale);
            let show_item = MenuItem::with_id(app, "show_app", show_lbl, true, None::<&str>)?;
            let hide_item = MenuItem::with_id(app, "hide_app", hide_lbl, true, None::<&str>)?;
            let toggle_item =
                MenuItem::with_id(app, "toggle_mode", toggle_lbl, true, None::<&str>)?;
            let settings_item =
                MenuItem::with_id(app, "open_settings", settings_lbl, true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let autostart_item = CheckMenuItem::with_id(
                app,
                "autostart",
                autostart_lbl,
                true,
                settings.general.autostart,
                None::<&str>,
            )?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", quit_lbl, true, None::<&str>)?;
            let tray_menu = Menu::with_items(
                app,
                &[
                    &show_item,
                    &hide_item,
                    &toggle_item,
                    &settings_item,
                    &sep1,
                    &autostart_item,
                    &sep2,
                    &quit_item,
                ],
            )?;

            app.manage(commands::TrayMenuState {
                show_item,
                hide_item,
                toggle_item,
                settings_item,
                autostart_item,
                quit_item,
            });

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .tooltip("DesktopCalendar")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show_app" => {
                        let _ = commands::show_main_window(app);
                    }
                    "hide_app" => {
                        let _ = commands::hide_main_window(app);
                    }
                    "toggle_mode" => {
                        let _ = commands::toggle_window_mode_internal(app);
                    }
                    "open_settings" => {
                        let _ = commands::show_main_window(app);
                        let _ = app.emit("ui:open_settings", ());
                    }
                    "autostart" => {
                        let _ = commands::toggle_autostart_from_tray(app);
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let _ = commands::handle_tray_left_click(tray.app_handle());
                    }
                });
            #[cfg(target_os = "macos")]
            {
                if let Ok(tray_img) =
                    tauri::image::Image::from_bytes(include_bytes!("../icons/tray-template.png"))
                {
                    tray_builder = tray_builder.icon_templated(tray_img);
                } else if let Some(icon) = app.default_window_icon().cloned() {
                    tray_builder = tray_builder.icon(icon);
                }
            }
            #[cfg(not(target_os = "macos"))]
            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _ = tray_builder.build(app);

            // Global shortcut to toggle desktop <-> floating mode
            commands::register_toggle_shortcut(app.handle(), &settings.general.global_shortcut);

            // Background scheduler: one-shot auto-complete for ended meetings every 30s
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(30));
                loop {
                    interval.tick().await;
                    let db = handle.state::<Arc<Database>>();
                    if let Ok(changed) = db.auto_complete_ended_meetings(Utc::now().timestamp()) {
                        if changed > 0 {
                            server::bump_data_version();
                            let _ = handle.emit(
                                "todos:changed",
                                serde_json::json!({ "reason": "auto_complete" }),
                            );
                        }
                    }
                }
            });

            // Background scheduler: native OS reminder notifications every 15s (no backfill)
            let reminder_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(15));
                loop {
                    interval.tick().await;
                    let db = reminder_handle.state::<Arc<Database>>();
                    if let Ok(due_list) = db.pop_due_reminders(Utc::now().timestamp()) {
                        let is_en = db
                            .get_settings()
                            .map(|s| s.window.locale == "en-US")
                            .unwrap_or(false);
                        for todo in due_list {
                            let prefix = match (todo.kind, is_en) {
                                (TodoKind::Meeting, true) => "Meeting Reminder",
                                (TodoKind::Task, true) => "Task Reminder",
                                (TodoKind::Meeting, false) => "会议提醒",
                                (TodoKind::Task, false) => "待办提醒",
                            };
                            let lead = todo.remind_before_minutes.unwrap_or(0);
                            let body = match (lead, is_en) {
                                (0, true) => format!("{} is starting now", todo.title),
                                (m, true) => format!("{} starts in {} min", todo.title, m),
                                (0, false) => format!("{} 现在开始", todo.title),
                                (m, false) => format!("{} 将在 {} 分钟后开始", todo.title, m),
                            };
                            if let Err(err) = reminder_handle
                                .notification()
                                .builder()
                                .title(prefix)
                                .body(&body)
                                .show()
                            {
                                eprintln!("[reminder] failed to show OS notification: {err}");
                            }
                            let _ = reminder_handle.emit(
                                "reminder:triggered",
                                serde_json::json!({
                                    "id": todo.id,
                                    "title": prefix,
                                    "body": body,
                                    "link": todo.link,
                                    "kind": todo.kind.as_str(),
                                }),
                            );
                        }
                    }
                }
            });

            // Background scheduler: poll enabled ICS / HTTP Pull / Plugin sources every 60s
            let sync_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(60));
                let mut cached_http: Option<(crate::domain::ProxySettings, reqwest::Client)> = None;
                loop {
                    interval.tick().await;
                    let now = Utc::now().timestamp();
                    let db = sync_handle.state::<Arc<Database>>();
                    let registry =
                        sync_handle.state::<Arc<plugins::registry::PluginRegistry>>();
                    let Ok(sources) = db.list_sources() else {
                        continue;
                    };
                    for src in sources {
                        if !src.enabled || src.source_type == SourceType::LocalPush {
                            continue;
                        }
                        if src.source_type == SourceType::Plugin {
                            let pid = src
                                .config_json
                                .get("plugin_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if registry.get(pid).is_none() {
                                let missing_err =
                                    plugins::provider::format_plugin_missing_error(pid);
                                if src.last_sync_error.as_deref() != Some(missing_err.as_str()) {
                                    let _ = db.record_source_sync_status(
                                        &src.id,
                                        false,
                                        Some(&missing_err),
                                    );
                                }
                                continue;
                            }
                        }
                        let poll_mins = src
                            .config_json
                            .get("poll_interval_minutes")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(15)
                            .max(1);
                        let is_due = match src.last_sync_at {
                            None => true,
                            Some(last) => now - last >= poll_mins * 60,
                        };
                        if is_due {
                            let sync_res = if src.source_type == SourceType::Plugin {
                                plugins::provider::sync_plugin_source(&db, &registry, &src.id).await
                            } else {
                                let proxy_settings = db
                                    .get_settings()
                                    .map(|s| s.proxy)
                                    .unwrap_or_default();
                                let client = match &cached_http {
                                    Some((cached_proxy, client)) if cached_proxy == &proxy_settings => {
                                        client.clone()
                                    }
                                    _ => {
                                        let built = net::build_http_client(
                                            &proxy_settings,
                                            net::ProxyScope::Feeds,
                                            Duration::from_secs(20),
                                            false,
                                        )
                                        .unwrap_or_else(|_| reqwest::Client::new());
                                        cached_http = Some((proxy_settings, built.clone()));
                                        built
                                    }
                                };
                                SyncEngine::sync_pull_source(&db, &src.id, client).await
                            };
                            if let Ok(report) = sync_res {
                                if report.created + report.updated + report.deleted > 0 {
                                    server::bump_data_version();
                                    let _ = sync_handle.emit(
                                        "todos:changed",
                                        serde_json::json!({ "reason": "sync" }),
                                    );
                                }
                            }
                        }
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_todos,
            commands::create_todo,
            commands::update_todo,
            commands::toggle_todo_complete,
            commands::delete_todo,
            commands::reorder_todos,
            commands::reschedule_todos,
            commands::get_settings,
            commands::update_settings,
            commands::export_backup_json,
            commands::restore_backup_json,
            commands::apply_sync_rules_to_existing,
            commands::test_ai_connection,
            commands::generate_ai_report,
            commands::regenerate_push_token,
            commands::set_window_mode,
            commands::toggle_window_mode,
            commands::hide_to_tray,
            commands::set_window_locked,
            commands::set_window_opacity,
            commands::save_window_layout,
            commands::open_external_url,
            commands::send_test_notification,
            commands::list_sources,
            commands::create_source,
            commands::update_source,
            commands::delete_source,
            commands::trigger_source_sync,
            commands::import_local_file,
            commands::check_for_updates,
            commands::list_system_fonts,
            commands::get_platform_capabilities,
            commands::list_plugins,
            commands::reload_plugins,
            commands::inspect_plugin_package,
            commands::install_plugin_package,
            commands::uninstall_plugin,
            commands::open_plugins_dir,
            commands::open_pecofence_plugin_dir,
            commands::test_plugin_source,
            commands::get_plugin_source_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DesktopCalendar");
}
