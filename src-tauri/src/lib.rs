pub mod commands;
pub mod db;
pub mod domain;
pub mod platform;
pub mod server;
pub mod sync;

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, WindowEvent};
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
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
            }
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
            let db = Arc::new(
                Database::open(&data_dir.join("data.db"))
                    .expect("failed to initialize sqlite database"),
            );

            let settings = db.get_settings().unwrap_or_default();
            let now = Utc::now().timestamp();
            let _ = db.auto_complete_ended_meetings(now);
            let _ = db.silence_missed_reminders(now);

            let http_client = reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .build()
                .expect("failed to build reqwest client");
            let push_mgr = LocalPushServerManager::new();

            app.manage(db);
            app.manage(http_client);
            push_mgr.reconfigure(app.handle().clone(), &settings.local_push);
            app.manage(push_mgr);

            if let Some(window) = app.get_webview_window("main") {
                // Restore saved size & position (clamped to available monitor bounds)
                let w = settings.window.width.max(420);
                let h = settings.window.height.max(420);
                let _ = window.set_size(PhysicalSize::new(w, h));
                if let (Some(x), Some(y)) = (settings.window.x, settings.window.y) {
                    let mut target_x = x;
                    let mut target_y = y;
                    if let Ok(monitors) = window.available_monitors() {
                        let visible_on_any = monitors.iter().any(|m| {
                            let pos = m.position();
                            let sz = m.size();
                            target_x >= pos.x - (w as i32 / 2)
                                && target_x <= pos.x + sz.width as i32 - 80
                                && target_y >= pos.y
                                && target_y <= pos.y + sz.height as i32 - 80
                        });
                        if !visible_on_any {
                            if let Ok(Some(primary)) = window.primary_monitor() {
                                let p = primary.position();
                                target_x = p.x + 60;
                                target_y = p.y + 60;
                            }
                        }
                    }
                    let _ = window.set_position(PhysicalPosition::new(target_x, target_y));
                }

                let _ = platform::apply_window_mode(&window, settings.window.mode);
                let _ = window.set_resizable(!settings.window.locked);

                // Persist moved/resized bounds automatically
                let win_handle = app.handle().clone();
                window.on_window_event(move |event| match event {
                    WindowEvent::Moved(pos) => {
                        let db = win_handle.state::<Arc<Database>>();
                        if let Ok(mut s) = db.get_settings() {
                            s.window.x = Some(pos.x);
                            s.window.y = Some(pos.y);
                            let _ = db.save_settings(&s);
                        }
                    }
                    WindowEvent::Resized(size) => {
                        if size.width >= 420 && size.height >= 420 {
                            let db = win_handle.state::<Arc<Database>>();
                            if let Ok(mut s) = db.get_settings() {
                                s.window.width = size.width;
                                s.window.height = size.height;
                                let _ = db.save_settings(&s);
                            }
                        }
                    }
                    _ => {}
                });
            }

            // System tray icon & menu
            let toggle_item =
                MenuItem::with_id(app, "toggle_mode", "切换浮起 / 嵌入桌面", true, None::<&str>)?;
            let settings_item =
                MenuItem::with_id(app, "open_settings", "设置...", true, None::<&str>)?;
            let quit_item =
                MenuItem::with_id(app, "quit", "退出 DesktopCalendar", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let tray_menu =
                Menu::with_items(app, &[&toggle_item, &settings_item, &sep, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("DesktopCalendar")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle_mode" => {
                        let _ = commands::toggle_window_mode_internal(app);
                    }
                    "open_settings" => {
                        let _ = commands::apply_and_persist_window_mode(
                            app,
                            &app.state::<Arc<Database>>(),
                            crate::domain::WindowMode::Floating,
                        );
                        let _ = app.emit("ui:open_settings", ());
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
                        let _ = commands::toggle_window_mode_internal(tray.app_handle());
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
                        for todo in due_list {
                            let prefix = match todo.kind {
                                TodoKind::Meeting => "会议提醒",
                                TodoKind::Task => "待办提醒",
                            };
                            let lead = todo.remind_before_minutes.unwrap_or(0);
                            let body = if lead == 0 {
                                format!("{} 现在开始", todo.title)
                            } else {
                                format!("{} 将在 {} 分钟后开始", todo.title, lead)
                            };
                            let _ = reminder_handle
                                .notification()
                                .builder()
                                .title(prefix)
                                .body(body)
                                .show();
                        }
                    }
                }
            });

            // Background scheduler: poll enabled ICS / HTTP Pull sources every 60s
            let sync_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(60));
                loop {
                    interval.tick().await;
                    let now = Utc::now().timestamp();
                    let db = sync_handle.state::<Arc<Database>>();
                    let client = sync_handle.state::<reqwest::Client>().inner().clone();
                    let Ok(sources) = db.list_sources() else {
                        continue;
                    };
                    for src in sources {
                        if !src.enabled || src.source_type == SourceType::LocalPush {
                            continue;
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
                            if let Ok(report) =
                                SyncEngine::sync_pull_source(&db, &src.id, client.clone()).await
                            {
                                if report.created + report.updated + report.deleted > 0 {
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
            commands::get_settings,
            commands::update_settings,
            commands::regenerate_push_token,
            commands::set_window_mode,
            commands::toggle_window_mode,
            commands::set_window_locked,
            commands::set_window_opacity,
            commands::save_window_layout,
            commands::open_external_url,
            commands::list_sources,
            commands::create_source,
            commands::update_source,
            commands::delete_source,
            commands::trigger_source_sync,
            commands::import_local_file,
            commands::check_for_updates,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DesktopCalendar");
}
