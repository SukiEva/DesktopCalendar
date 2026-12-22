use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWindow, NSWindowCollectionBehavior};
use tauri::WebviewWindow;

use crate::domain::WindowMode;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowLevelForKey(key: i32) -> i32;
}

/// kCGDesktopIconWindowLevelKey = 18; +1 places the window directly above Finder icons
/// and below all normal application windows so clicks and Chinese IME work reliably.
const K_CG_DESKTOP_ICON_WINDOW_LEVEL_KEY: i32 = 18;
/// kCGNormalWindowLevelKey = 4; standard application window level (not always-on-top).
const K_CG_NORMAL_WINDOW_LEVEL_KEY: i32 = 4;

pub fn apply_window_mode(window: &WebviewWindow, mode: WindowMode) -> Result<(), String> {
    let ns_ptr = window.ns_window().map_err(|e| e.to_string())?;
    unsafe {
        let ns_window: &NSWindow = &*(ns_ptr as *const NSWindow);
        match mode {
            WindowMode::Desktop => {
                let desktop_level = CGWindowLevelForKey(K_CG_DESKTOP_ICON_WINDOW_LEVEL_KEY) + 1;
                ns_window.setLevel(desktop_level as isize);
                ns_window.setCollectionBehavior(
                    NSWindowCollectionBehavior::CanJoinAllSpaces
                        | NSWindowCollectionBehavior::Stationary
                        | NSWindowCollectionBehavior::IgnoresCycle
                        | NSWindowCollectionBehavior::FullScreenNone,
                );
                ns_window.setCanHide(false);
                ns_window.orderBack(None);
            }
            WindowMode::Floating => {
                let normal_level = CGWindowLevelForKey(K_CG_NORMAL_WINDOW_LEVEL_KEY);
                ns_window.setLevel(normal_level as isize);
                ns_window.setCollectionBehavior(
                    NSWindowCollectionBehavior::MoveToActiveSpace
                        | NSWindowCollectionBehavior::IgnoresCycle,
                );
                ns_window.setCanHide(false);
                if let Some(mtm) = MainThreadMarker::new() {
                    let app = NSApplication::sharedApplication(mtm);
                    #[allow(deprecated)]
                    app.activateIgnoringOtherApps(true);
                }
                ns_window.makeKeyAndOrderFront(None);
            }
        }
    }
    Ok(())
}
