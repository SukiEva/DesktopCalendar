use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use tauri::WebviewWindow;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, S_FALSE, S_OK, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWCP_DONOTROUND, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
    DWMWA_EXCLUDED_FROM_PEEK, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
    REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, FindWindowExW, FindWindowW, GetAncestor, GetClassNameW, GetWindow,
    GetWindowLongPtrW, IsIconic, KillTimer, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, GA_ROOT, GWL_EXSTYLE, GW_HWNDPREV, HWND_BOTTOM, HWND_NOTOPMOST,
    HWND_TOP, HWND_TOPMOST, MINMAXINFO, SC_MINIMIZE, STYLESTRUCT, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSENDCHANGING, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, WINDOWPOS,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_GETMINMAXINFO, WM_STYLECHANGING,
    WM_SYSCOMMAND, WM_TIMER, WM_WINDOWPOSCHANGING, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

use crate::domain::WindowMode;

const SUBCLASS_ID: usize = 0xDC_2026;
const REASSERT_TIMER_ID: usize = 0xDC_2027;
const REASSERT_DELAY_MS: u32 = 80;
static DESKTOP_MODE_ACTIVE: AtomicBool = AtomicBool::new(true);
static HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

/// Locates the current Explorer desktop host window that owns `SHELLDLL_DefView`:
/// - Win11 24H2+ (or Win10 before first Win+D): `Progman`
/// - Win10 / Win11 <=23H2 after Win+D: top-level `WorkerW` containing `SHELLDLL_DefView`
unsafe fn find_desktop_host_window() -> Option<HWND> {
    let progman_cls: Vec<u16> = "Progman\0".encode_utf16().collect();
    let def_view_cls: Vec<u16> = "SHELLDLL_DefView\0".encode_utf16().collect();
    let workerw_cls: Vec<u16> = "WorkerW\0".encode_utf16().collect();

    let progman = FindWindowW(PCWSTR(progman_cls.as_ptr()), PCWSTR::null()).unwrap_or_default();
    if !progman.0.is_null() {
        let def_view = FindWindowExW(
            progman,
            HWND::default(),
            PCWSTR(def_view_cls.as_ptr()),
            PCWSTR::null(),
        )
        .unwrap_or_default();
        if !def_view.0.is_null() {
            return Some(progman);
        }
    }

    let mut worker = HWND::default();
    loop {
        worker = FindWindowExW(
            HWND::default(),
            worker,
            PCWSTR(workerw_cls.as_ptr()),
            PCWSTR::null(),
        )
        .unwrap_or_default();
        if worker.0.is_null() {
            break;
        }
        let def_view = FindWindowExW(
            worker,
            HWND::default(),
            PCWSTR(def_view_cls.as_ptr()),
            PCWSTR::null(),
        )
        .unwrap_or_default();
        if !def_view.0.is_null() {
            return Some(worker);
        }
    }

    if !progman.0.is_null() {
        Some(progman)
    } else {
        None
    }
}

/// Returns true if `hwnd` (or its top-level root ancestor, e.g. `SysListView32` -> `WorkerW`/`Progman`)
/// is the Explorer desktop host window.
unsafe fn is_desktop_host_window(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let root = GetAncestor(hwnd, GA_ROOT);
    let candidate = if root.0.is_null() { hwnd } else { root };

    if let Some(host) = find_desktop_host_window() {
        if candidate == host {
            return true;
        }
    }

    let mut buf = [0u16; 64];
    let len = GetClassNameW(candidate, &mut buf);
    if len <= 0 {
        return false;
    }
    let class_name = String::from_utf16_lossy(&buf[..len as usize]);
    if class_name != "Progman" && class_name != "WorkerW" {
        return false;
    }
    let def_view_class: Vec<u16> = "SHELLDLL_DefView\0".encode_utf16().collect();
    let has_def_view = !FindWindowExW(
        candidate,
        HWND::default(),
        PCWSTR(def_view_class.as_ptr()),
        PCWSTR::null(),
    )
    .unwrap_or_default()
    .0
    .is_null();
    has_def_view || class_name == "Progman"
}

/// Places `target` directly above the Explorer desktop host window:
/// - In normal desktop state: directly below all normal windows and directly above the desktop.
/// - During Win+D (Show Desktop): Explorer raises the desktop host to the top of normal windows,
///   so inserting directly above it keeps the widget visible on the desktop.
unsafe fn place_above_desktop_host(target: HWND) {
    if IsIconic(target).as_bool() {
        let _ = ShowWindow(target, SW_RESTORE);
    }

    let insert_after = match find_desktop_host_window() {
        Some(desktop_host) => {
            let prev = GetWindow(desktop_host, GW_HWNDPREV).unwrap_or_default();
            if prev == target {
                return;
            }
            if prev.0.is_null() {
                HWND_TOP
            } else {
                prev
            }
        }
        None => HWND_BOTTOM,
    };

    let _ = SetWindowPos(
        target,
        insert_after,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING,
    );
}

/// Rainmeter-style foreground & minimize hook: keeps the widget directly above the desktop host
/// during Win+D (Show Desktop) and beneath normal applications when switching back.
unsafe extern "system" fn foreground_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    if !DESKTOP_MODE_ACTIVE.load(Ordering::Relaxed) {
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

    match event {
        EVENT_SYSTEM_FOREGROUND => {
            place_above_desktop_host(target);
            // Explorer may finish raising WorkerW/Progman slightly after EVENT_SYSTEM_FOREGROUND
            if is_desktop_host_window(hwnd) {
                let _ = SetTimer(target, REASSERT_TIMER_ID, REASSERT_DELAY_MS, None);
            }
        }
        EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND => {
            let _ = SetTimer(target, REASSERT_TIMER_ID, REASSERT_DELAY_MS, None);
        }
        _ => {}
    }
}

/// Restores `hwnd` to the normal (non-topmost) Z-band and reliably brings it above other windows.
unsafe fn place_normal_window(hwnd: HWND) {
    if IsIconic(hwnd).as_bool() {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    } else {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    // Transient TOPMOST -> NOTOPMOST reliably raises a tray/background window above other apps
    // on Windows without keeping it permanently always-on-top.
    let _ = SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOSENDCHANGING,
    );
    let _ = SetWindowPos(
        hwnd,
        HWND_NOTOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOSENDCHANGING,
    );
    let _ = SetWindowPos(
        hwnd,
        HWND_TOP,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOSENDCHANGING,
    );
    let _ = BringWindowToTop(hwnd);
    let _ = SetForegroundWindow(hwnd);
}

pub fn on_window_hidden(window: &WebviewWindow) {
    DESKTOP_MODE_ACTIVE.store(false, Ordering::SeqCst);
    if let Ok(raw_hwnd) = window.hwnd() {
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            let _ = KillTimer(hwnd, REASSERT_TIMER_ID);
        }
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
        WM_GETMINMAXINFO => {
            // For borderless windows (decorations: false), restrict maximized bounds to the
            // monitor's work area so maximizing / Aero Snap never covers the Windows Taskbar.
            if lparam.0 != 0 {
                let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                    let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
                    mmi.ptMaxPosition.x = mi.rcWork.left - mi.rcMonitor.left;
                    mmi.ptMaxPosition.y = mi.rcWork.top - mi.rcMonitor.top;
                    mmi.ptMaxSize.x = mi.rcWork.right - mi.rcWork.left;
                    mmi.ptMaxSize.y = mi.rcWork.bottom - mi.rcWork.top;
                    return LRESULT(0);
                }
            }
        }
        WM_SYSCOMMAND
            if DESKTOP_MODE_ACTIVE.load(Ordering::Relaxed)
                && (wparam.0 & 0xFFF0) == SC_MINIMIZE as usize =>
        {
            // Prevent Win+D / Win+M from minimizing the pinned desktop widget
            return LRESULT(0);
        }
        WM_TIMER if wparam.0 == REASSERT_TIMER_ID => {
            let _ = KillTimer(hwnd, REASSERT_TIMER_ID);
            if DESKTOP_MODE_ACTIVE.load(Ordering::Relaxed) {
                place_above_desktop_host(hwnd);
            }
            return LRESULT(0);
        }
        WM_WINDOWPOSCHANGING => {
            if lparam.0 != 0 {
                let pos = &mut *(lparam.0 as *mut WINDOWPOS);
                if DESKTOP_MODE_ACTIVE.load(Ordering::Relaxed) {
                    // Keep window at desktop z-order even when clicked to type / use Chinese IME
                    pos.flags |= SWP_NOZORDER;
                }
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
            let _ = SetWinEventHook(
                EVENT_SYSTEM_MINIMIZESTART,
                EVENT_SYSTEM_MINIMIZEEND,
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
            // Disable Win11 DWM native rounding & 1px border so transparent WebView2's CSS rounded-2xl
            // renders cleanly without mismatched corner arcs or square background artifacts.
            let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner_pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
            let border_none: u32 = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&border_none as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let next_ex = (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_ex);
        }

        match mode {
            WindowMode::Desktop => {
                DESKTOP_MODE_ACTIVE.store(true, Ordering::SeqCst);
                place_above_desktop_host(hwnd);
            }
            WindowMode::Floating => {
                DESKTOP_MODE_ACTIVE.store(false, Ordering::SeqCst);
                let _ = KillTimer(hwnd, REASSERT_TIMER_ID);
                place_normal_window(hwnd);
            }
        }
    }
    Ok(())
}

/// Hints WebView2 (Runtime 114+) to trim V8/Blink/compositor caches when unfocused/idle
/// without suspending JS timers or IPC event listeners.
pub fn set_webview_low_memory(window: &WebviewWindow, low_memory: bool) {
    let _ = window.with_webview(move |wv| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
            ICoreWebView2_19,
        };
        use windows_core::Interface;

        let Ok(core_webview) = wv.controller().CoreWebView2() else {
            return;
        };
        let Ok(webview_19) = core_webview.cast::<ICoreWebView2_19>() else {
            return;
        };
        let level = if low_memory {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        let _ = webview_19.SetMemoryUsageTargetLevel(level);
    });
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

/// Ensures the app's AppUserModelID is registered under HKCU so Windows 10/11
/// Toast notifications work in both portable (.zip) and installed builds without admin rights.
pub fn ensure_notification_aumid(app_id: &str, display_name: &str) {
    let subkey: Vec<u16> = format!("Software\\Classes\\AppUserModelId\\{app_id}\0")
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "DisplayName\0".encode_utf16().collect();
    let display: Vec<u16> = format!("{display_name}\0").encode_utf16().collect();

    unsafe {
        let mut hkey = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        );
        if status.is_ok() {
            let bytes =
                std::slice::from_raw_parts(display.as_ptr() as *const u8, display.len() * 2);
            let _ = RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes));
            let _ = RegCloseKey(hkey);
        }
    }
}
