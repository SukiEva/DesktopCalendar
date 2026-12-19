use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use tauri::WebviewWindow;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, S_FALSE, S_OK, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_EXCLUDED_FROM_PEEK};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetClassNameW, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos,
    EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, HWND_BOTTOM, HWND_TOP, HWND_TOPMOST, STYLESTRUCT,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSENDCHANGING, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNORMAL,
    WINDOWPOS, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_STYLECHANGING,
    WM_WINDOWPOSCHANGING, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

use crate::domain::WindowMode;

const SUBCLASS_ID: usize = 0xDC_2026;
static DESKTOP_MODE_ACTIVE: AtomicBool = AtomicBool::new(true);
static HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

/// Returns true if `hwnd` is the Explorer desktop host elevated during Win+D:
/// - Win10 / Win11 <=23H2: top-level `WorkerW` containing `SHELLDLL_DefView`
/// - Win11 24H2+: `Progman` itself (which directly owns `SHELLDLL_DefView`)
unsafe fn is_desktop_host_window(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut buf);
    if len <= 0 {
        return false;
    }
    let class_name = String::from_utf16_lossy(&buf[..len as usize]);
    if class_name != "Progman" && class_name != "WorkerW" {
        return false;
    }
    let def_view_class: Vec<u16> = "SHELLDLL_DefView\0".encode_utf16().collect();
    let has_def_view = !FindWindowExW(
        hwnd,
        HWND::default(),
        PCWSTR(def_view_class.as_ptr()),
        PCWSTR::null(),
    )
    .unwrap_or_default()
    .0
    .is_null();
    has_def_view || class_name == "Progman"
}

/// Rainmeter-style foreground hook: keeps the widget visible above the desktop host on Win+D,
/// and sinks it back to HWND_BOTTOM as soon as a normal application takes foreground.
unsafe extern "system" fn foreground_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    if event != EVENT_SYSTEM_FOREGROUND || !DESKTOP_MODE_ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let target_raw = MAIN_HWND.load(Ordering::Relaxed);
    if target_raw == 0 {
        return;
    }
    let target = HWND(target_raw as *mut core::ffi::c_void);
    if hwnd == target {
        return;
    }

    if is_desktop_host_window(hwnd) {
        // Explorer raised desktop host (Win+D) -> place widget directly above it without stealing focus
        let _ = SetWindowPos(
            target,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING,
        );
    } else {
        // Normal app focused -> ensure widget stays at the bottom desktop layer
        let _ = SetWindowPos(
            target,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING,
        );
    }
}

unsafe extern "system" fn desktop_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid_subclass: usize,
    _ref_data: usize,
) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING if DESKTOP_MODE_ACTIVE.load(Ordering::Relaxed) => {
            if lparam.0 != 0 {
                let pos = &mut *(lparam.0 as *mut WINDOWPOS);
                // Keep window at desktop z-order even when clicked to type / use Chinese IME
                pos.flags |= SWP_NOZORDER;
            }
        }
        WM_STYLECHANGING if wparam.0 as i32 == GWL_EXSTYLE.0 => {
            if lparam.0 != 0 {
                let style = &mut *(lparam.0 as *mut STYLESTRUCT);
                // Lock WS_EX_TOOLWINDOW so tao cannot revert it into Taskbar / Alt-Tab
                style.styleNew = (style.styleNew | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0;
            }
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

pub fn apply_window_mode(window: &WebviewWindow, mode: WindowMode) -> Result<(), String> {
    let hwnd = HWND(window.hwnd().map_err(|e| e.to_string())?.0);
    MAIN_HWND.store(hwnd.0 as isize, Ordering::SeqCst);

    unsafe {
        if !HOOKS_INSTALLED.swap(true, Ordering::SeqCst) {
            let _ = SetWindowSubclass(hwnd, Some(desktop_subclass_proc), SUBCLASS_ID, 0);
            let _ = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            let exclude = BOOL::from(true);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_EXCLUDED_FROM_PEEK,
                (&exclude as *const BOOL).cast(),
                std::mem::size_of::<BOOL>() as u32,
            );
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let next_ex = (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_ex);
        }

        match mode {
            WindowMode::Desktop => {
                DESKTOP_MODE_ACTIVE.store(true, Ordering::SeqCst);
                let _ = SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING,
                );
            }
            WindowMode::Floating => {
                DESKTOP_MODE_ACTIVE.store(false, Ordering::SeqCst);
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOSENDCHANGING,
                );
            }
        }
    }
    Ok(())
}

/// Opens a URL directly via Win32 `ShellExecuteW` without spawning `cmd.exe`,
/// avoiding console creation, EDR/AV cmd inspection latency, and `&` shell escaping issues.
pub fn open_external_url(url: &str) -> Result<(), String> {
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let should_uninit = hr == S_OK || hr == S_FALSE;
        let res = ShellExecuteW(
            HWND::default(),
            PCWSTR(op.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if should_uninit {
            CoUninitialize();
        }
        let code = res.0 as isize;
        if code > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecuteW failed with code {code}"))
        }
    }
}
