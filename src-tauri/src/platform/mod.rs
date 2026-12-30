use tauri::WebviewWindow;

use crate::domain::WindowMode;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

pub fn apply_window_mode(window: &WebviewWindow, mode: WindowMode) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::apply_window_mode(window, mode)
    }
    #[cfg(target_os = "windows")]
    {
        windows::apply_window_mode(window, mode)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        match mode {
            WindowMode::Desktop => {
                window.set_always_on_top(false).map_err(|e| e.to_string())?;
                window.set_always_on_bottom(true).map_err(|e| e.to_string())?;
            }
            WindowMode::Floating => {
                window.set_always_on_bottom(false).map_err(|e| e.to_string())?;
                window.set_always_on_top(false).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}

pub fn set_webview_low_memory(window: &WebviewWindow, low_memory: bool) {
    #[cfg(target_os = "windows")]
    {
        windows::set_webview_low_memory(window, low_memory);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, low_memory);
    }
}

pub fn on_window_hidden(window: &WebviewWindow) {
    #[cfg(target_os = "windows")]
    {
        windows::on_window_hidden(window);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
    }
}

pub fn ensure_notification_aumid(app_id: &str, display_name: &str) {
    #[cfg(target_os = "windows")]
    {
        windows::ensure_notification_aumid(app_id, display_name);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app_id, display_name);
    }
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows::open_external_url(url)
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}
