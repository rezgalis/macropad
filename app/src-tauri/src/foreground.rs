// SPDX-License-Identifier: GPL-3.0-or-later
//! Reports the foreground window's exe and title: on focus changes, and when the focused window's title changes
//! (e.g. switching browser tabs). Our own windows and shell surfaces (taskbar, tray, Alt-Tab, Start) are ignored,
//! so opening the app or clicking the tray keeps the current profile.

use std::cell::RefCell;
use std::thread;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_NAMECHANGE, EVENT_SYSTEM_FOREGROUND, EnumWindows, GW_OWNER, GWL_EXSTYLE,
    GetClassNameW, GetForegroundWindow, GetMessageW, GetWindow, GetWindowLongPtrW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, MSG, WINEVENT_OUTOFCONTEXT, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, PWSTR};

/// Window classes of transient shell surfaces, which never count as the foreground app.
const SHELL_CLASSES: &[&str] = &[
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "Windows.UI.Core.CoreWindow",
];

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Window {
    /// File name, e.g. `Code.exe`. Empty if the process could not be queried.
    pub exe: String,
    pub title: String,
}

struct State {
    on_change: Box<dyn Fn(Window)>,
    last: Option<Window>,
    own_pid: u32,
}

thread_local! {
    // WinEvent callbacks run on the thread that set the hook, so the state lives there.
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

pub fn start(on_change: impl Fn(Window) + Send + 'static) {
    thread::Builder::new()
        .name("foreground".into())
        .spawn(move || run(Box::new(on_change)))
        .expect("spawn foreground thread");
}

fn run(on_change: Box<dyn Fn(Window)>) {
    STATE.with_borrow_mut(|s| *s = Some(State { on_change, last: None, own_pid: std::process::id() }));
    unsafe {
        let hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_NAMECHANGE]
            .map(|event| SetWinEventHook(event, event, None, Some(on_win_event), 0, 0, WINEVENT_OUTOFCONTEXT));
        if hooks.iter().any(|h| h.is_invalid()) {
            eprintln!("foreground: SetWinEventHook failed");
        }
        report(GetForegroundWindow());
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn on_win_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    // Name changes fire for every object system-wide: keep only the foreground window's own title.
    // 0 is OBJID_WINDOW and CHILDID_SELF.
    if event == EVENT_OBJECT_NAMECHANGE && (id_object != 0 || id_child != 0 || hwnd != unsafe { GetForegroundWindow() }) {
        return;
    }
    report(hwnd);
}

fn report(hwnd: HWND) {
    if hwnd.is_invalid() {
        return;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else { return };
        if pid == state.own_pid || is_shell_surface(hwnd) {
            return;
        }
        let window = Window { exe: exe_name(pid).unwrap_or_default(), title: window_title(hwnd) };
        if state.last.as_ref() != Some(&window) {
            state.last = Some(window.clone());
            (state.on_change)(window);
        }
    });
}

fn is_shell_surface(hwnd: HWND) -> bool {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    let class = String::from_utf16_lossy(&buf[..len.max(0) as usize]);
    SHELL_CLASSES.contains(&class.as_str())
}

/// Top-level app windows a user could switch to (visible, titled, not tool or cloaked windows), sorted by exe.
pub fn list_windows() -> Vec<Window> {
    let mut found: Vec<Window> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect_window), LPARAM(&mut found as *mut Vec<Window> as isize));
    }
    found.sort_by_key(|w| (w.exe.to_lowercase(), w.title.clone()));
    found.dedup();
    found
}

unsafe extern "system" fn collect_window(hwnd: HWND, found: LPARAM) -> BOOL {
    let found = unsafe { &mut *(found.0 as *mut Vec<Window>) };
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, size_of::<u32>() as u32);
        if !IsWindowVisible(hwnd).as_bool()
            || GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| !owner.is_invalid())
            || ex_style & WS_EX_TOOLWINDOW.0 != 0
            || cloaked != 0
            || is_shell_surface(hwnd)
        {
            return true.into();
        }
        let title = window_title(hwnd);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if !title.is_empty() && pid != std::process::id() {
            found.push(Window { exe: exe_name(pid).unwrap_or_default(), title });
        }
    }
    true.into()
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn exe_name(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().map(str::to_owned)
    }
}
