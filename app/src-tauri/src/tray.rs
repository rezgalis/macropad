// SPDX-License-Identifier: GPL-3.0-or-later
//! Tray icon and menu: pad and profile status, manual profile choice, Open, Edit config, Quit.

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::engine::Status;

const TRAY_ID: &str = "main";
const AUTO_ID: &str = "profile-auto";
const PROFILE_PREFIX: &str = "profile:";

/// Called with the chosen profile name, or `None` for automatic.
pub type OnProfile = fn(&AppHandle, Option<String>);

struct TrayState {
    pad: MenuItem<Wry>,
    profile: MenuItem<Wry>,
    profiles_menu: Submenu<Wry>,
    auto: CheckMenuItem<Wry>,
    /// One item per profile, in config order.
    profile_items: Mutex<Vec<CheckMenuItem<Wry>>>,
    /// Last status, to restore check marks after a click toggles one.
    last: Mutex<Option<Status>>,
    /// Pad and profile text, combined into the tooltip.
    texts: Mutex<(String, String)>,
    config_path: Mutex<Option<PathBuf>>,
}

pub fn create(app: &AppHandle, on_profile: OnProfile) -> tauri::Result<()> {
    let pad = MenuItem::with_id(app, "pad", "Pad: not connected", false, None::<&str>)?;
    let profile = MenuItem::with_id(app, "profile", "Profile: –", false, None::<&str>)?;
    let auto = CheckMenuItem::with_id(app, AUTO_ID, "Automatic", true, true, None::<&str>)?;
    let profiles_menu =
        Submenu::with_id_and_items(app, "profiles", "Switch profile", true, &[&auto, &PredefinedMenuItem::separator(app)?])?;
    let open = MenuItem::with_id(app, "open", "Open Macropad", true, None::<&str>)?;
    let config = MenuItem::with_id(app, "config", "Edit config file", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&pad, &profile, &profiles_menu, &sep, &open, &config, &quit])?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().expect("bundle icon").clone())
        .tooltip("Macropad")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "config" => edit_config(app),
            "quit" => app.exit(0),
            AUTO_ID => {
                on_profile(app, None);
                restore_checks(app);
            }
            id => {
                if let Some(name) = id.strip_prefix(PROFILE_PREFIX) {
                    on_profile(app, Some(name.to_owned()));
                    restore_checks(app);
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;

    app.manage(TrayState {
        pad,
        profile,
        profiles_menu,
        auto,
        profile_items: Mutex::new(Vec::new()),
        last: Mutex::new(None),
        texts: Mutex::new(("not connected".into(), "–".into())),
        config_path: Mutex::new(None),
    });
    Ok(())
}

/// e.g. "connected (firmware 2.0.0)"
pub fn set_pad(app: &AppHandle, text: &str) {
    let state = app.state::<TrayState>();
    let _ = state.pad.set_text(format!("Pad: {text}"));
    state.texts.lock().unwrap().0 = text.into();
    update_tooltip(app);
}

pub fn set_status(app: &AppHandle, status: &Status) {
    let state = app.state::<TrayState>();
    let _ = state.profile.set_text(format!("Profile: {}", status.profile));
    state.texts.lock().unwrap().1 = status.profile.clone();
    update_tooltip(app);

    let names_changed = state.last.lock().unwrap().as_ref().is_none_or(|last| last.profiles != status.profiles);
    if names_changed {
        rebuild_profiles(app, &status.profiles);
    }
    *state.last.lock().unwrap() = Some(status.clone());
    restore_checks(app);
}

fn rebuild_profiles(app: &AppHandle, names: &[String]) {
    let state = app.state::<TrayState>();
    let mut items = state.profile_items.lock().unwrap();
    for item in items.drain(..) {
        let _ = state.profiles_menu.remove(&item);
    }
    for name in names {
        if let Ok(item) = CheckMenuItem::with_id(app, format!("{PROFILE_PREFIX}{name}"), name, true, false, None::<&str>) {
            let _ = state.profiles_menu.append(&item);
            items.push(item);
        }
    }
}

/// Checks "Automatic" or the manually chosen profile, from the last status.
fn restore_checks(app: &AppHandle) {
    let state = app.state::<TrayState>();
    let last = state.last.lock().unwrap();
    let Some(status) = last.as_ref() else { return };
    let _ = state.auto.set_checked(!status.manual);
    for (item, name) in state.profile_items.lock().unwrap().iter().zip(&status.profiles) {
        let _ = item.set_checked(status.manual && *name == status.profile);
    }
}

pub fn set_config_path(app: &AppHandle, path: PathBuf) {
    *app.state::<TrayState>().config_path.lock().unwrap() = Some(path);
}

fn update_tooltip(app: &AppHandle) {
    let (pad, profile) = app.state::<TrayState>().texts.lock().unwrap().clone();
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(format!("Macropad: {profile}\npad {pad}")));
    }
}

pub fn edit_config(app: &AppHandle) {
    if let Some(path) = app.state::<TrayState>().config_path.lock().unwrap().as_ref() {
        // .json often has no default editor, so use Notepad.
        let _ = std::process::Command::new("notepad.exe").arg(path).spawn();
    }
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
