// SPDX-License-Identifier: GPL-3.0-or-later

// Input injection (actions.rs), foreground tracking (foreground.rs), the config path (config.rs) and "Edit config
// file" (tray.rs) use Win32. A port replaces those; see docs/roadmap.md, "macOS port".
#[cfg(not(windows))]
compile_error!("Macropad currently builds for Windows only (see docs/roadmap.md, \"macOS port\").");

mod actions;
mod config;
mod device;
mod engine;
mod foreground;
mod gestures;
mod protocol;
mod resolver;
mod tray;

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

use config::Config;
use device::{Device, PadEvent};
use engine::{Engine, Msg, Outputs, Status};
use foreground::Window;
use protocol::Leds;

#[derive(Default)]
struct AppState {
    device: Mutex<Option<Device>>,
    engine: Mutex<Option<Engine>>,
    engine_tx: Mutex<Option<Sender<Msg>>>,
    config_path: Mutex<PathBuf>,
    /// Firmware version while the pad is connected.
    firmware: Mutex<Option<String>>,
    /// Number of keys the connected pad reported, kept after it is unplugged so the editor keeps its layout.
    keys: Mutex<Option<u8>>,
    status: Mutex<Option<Status>>,
}

impl AppState {
    fn send(&self, msg: Msg) {
        if let Some(tx) = self.engine_tx.lock().unwrap().as_ref() {
            let _ = tx.send(msg);
        }
    }
}

#[derive(Serialize)]
struct Snapshot {
    firmware: Option<String>,
    keys: Option<u8>,
    status: Option<Status>,
}

#[tauri::command]
fn snapshot(state: State<AppState>) -> Snapshot {
    Snapshot {
        firmware: state.firmware.lock().unwrap().clone(),
        keys: *state.keys.lock().unwrap(),
        status: state.status.lock().unwrap().clone(),
    }
}

#[derive(Serialize)]
struct ConfigText {
    path: String,
    text: String,
}

#[tauri::command]
fn load_config(state: State<AppState>) -> Result<ConfigText, String> {
    let path = state.config_path.lock().unwrap().clone();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Ok(ConfigText { path: path.display().to_string(), text })
}

/// Validates and writes the config. `base` is the text the editor loaded, so edits made elsewhere in the meantime
/// are not overwritten silently.
#[tauri::command]
fn save_config(state: State<AppState>, text: String, base: String) -> Result<(), String> {
    let path = state.config_path.lock().unwrap().clone();
    if std::fs::read_to_string(&path).unwrap_or_default() != base {
        return Err("config.json changed on disk after it was loaded here. Reload to see those changes.".into());
    }
    Config::parse(&text)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("cannot save: {e}"))?;
    state.send(Msg::Reload);
    Ok(())
}

#[tauri::command]
fn preview_colour(state: State<AppState>, colour: [u8; 3], brightness: u8) {
    state.send(Msg::Preview { colour, brightness });
}

#[tauri::command]
fn set_profile(state: State<AppState>, profile: Option<String>) {
    state.send(Msg::SetManual(profile));
}

#[tauri::command]
fn edit_config_file(app: AppHandle) {
    tray::edit_config(&app);
}

#[derive(Serialize)]
struct Autostart {
    /// False in dev builds, which must not register themselves to start with Windows.
    supported: bool,
    enabled: bool,
}

/// Start with Windows lives in Windows' own startup list (HKCU Run), so turning it off in Task Manager sticks.
#[tauri::command]
fn get_autostart(app: AppHandle) -> Autostart {
    let supported = !cfg!(debug_assertions);
    Autostart { supported, enabled: supported && app.autolaunch().is_enabled().unwrap_or(false) }
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<Autostart, String> {
    if cfg!(debug_assertions) {
        return Err("Start with Windows only applies to the installed app.".into());
    }
    let launcher = app.autolaunch();
    if enabled { launcher.enable() } else { launcher.disable() }.map_err(|e| e.to_string())?;
    Ok(get_autostart(app))
}

/// Starting with Windows is on by default: the installed app turns it on once, on its first run.
fn apply_autostart_default(app: &AppHandle, config_path: &std::path::Path) {
    if cfg!(debug_assertions) {
        return;
    }
    let marker = config_path.with_file_name("autostart-default-applied");
    if marker.exists() {
        return;
    }
    match app.autolaunch().enable() {
        Ok(()) => {
            let _ = std::fs::write(&marker, "");
        }
        Err(e) => eprintln!("cannot enable start with Windows: {e}"),
    }
}

#[tauri::command]
fn running_apps() -> Vec<Window> {
    foreground::list_windows()
}

fn on_pad_event(app: &AppHandle, engine: &Sender<Msg>, event: PadEvent) {
    match event {
        PadEvent::Connected { ref firmware } => {
            *app.state::<AppState>().firmware.lock().unwrap() = Some(firmware.clone());
            tray::set_pad(app, &format!("connected (firmware {firmware})"));
            let _ = app.emit("pad", &event);
        }
        PadEvent::Info { keys, .. } => {
            *app.state::<AppState>().keys.lock().unwrap() = Some(keys);
            let _ = app.emit("pad", &event);
        }
        PadEvent::Outdated { ref firmware } => {
            tray::set_pad(app, &format!("firmware {firmware} is too old: reflash the pad"));
            let _ = app.emit("pad", &event);
        }
        PadEvent::Disconnected => {
            *app.state::<AppState>().firmware.lock().unwrap() = None;
            tray::set_pad(app, "not connected");
            let _ = engine.send(Msg::PadLost);
            let _ = app.emit("pad", &event);
        }
        PadEvent::Input(input) => {
            let _ = engine.send(Msg::Pad(input));
        }
    }
}

fn engine_outputs(app: &AppHandle) -> Outputs {
    let (a, b, c) = (app.clone(), app.clone(), app.clone());
    Outputs {
        set_leds: Box::new(move |leds| {
            if let Some(device) = a.state::<AppState>().device.lock().unwrap().as_ref() {
                device.set_leds(leds);
            }
        }),
        status: Box::new(move |status| {
            *b.state::<AppState>().status.lock().unwrap() = Some(status.clone());
            tray::set_status(&b, status);
            let _ = b.emit("status", status);
        }),
        log: Box::new(move |line| {
            let _ = c.emit("log", line);
        }),
    }
}

fn setup(app: &AppHandle) -> tauri::Result<()> {
    tray::create(app, |app, profile| app.state::<AppState>().send(Msg::SetManual(profile)))?;
    let path = config::default_path();
    if let Err(e) = config::ensure_exists(&path) {
        eprintln!("cannot create {}: {e}", path.display());
    }
    tray::set_config_path(app, path.clone());
    apply_autostart_default(app, &path);
    *app.state::<AppState>().config_path.lock().unwrap() = path.clone();

    // The device goes first so the engine's first LED update has somewhere to go; the engine's channel exists
    // before either, so pad input is never dropped.
    let (tx, rx) = mpsc::channel();
    *app.state::<AppState>().engine_tx.lock().unwrap() = Some(tx.clone());
    let (handle, pad_tx) = (app.clone(), tx.clone());
    let device = Device::start(Leds::solid([0, 0, 0]), move |event| on_pad_event(&handle, &pad_tx, event));
    *app.state::<AppState>().device.lock().unwrap() = Some(device);

    let fg_tx = tx.clone();
    let engine = Engine::start(tx, rx, path, engine_outputs(app));
    *app.state::<AppState>().engine.lock().unwrap() = Some(engine);
    foreground::start(move |window| {
        let _ = fg_tx.send(Msg::Foreground(window));
    });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // First, so a second launch (e.g. from the Start menu) only shows this instance's window and exits:
        // two instances would fight over the pad and both run every action.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| tray::show_window(app)))
        .plugin(tauri_plugin_autostart::Builder::new().app_name("Macropad").build())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            snapshot,
            load_config,
            save_config,
            preview_colour,
            set_profile,
            running_apps,
            edit_config_file,
            get_autostart,
            set_autostart
        ])
        .setup(|app| Ok(setup(app.handle())?))
        .on_window_event(|window, event| {
            // Closing the window keeps the tray app running.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                // Take each handle out before dropping it, so no lock is held while its thread is joined.
                // The engine goes first: it releases held keys. Dropping the device sends RELEASE.
                let engine = app.state::<AppState>().engine.lock().unwrap().take();
                drop(engine);
                let device = app.state::<AppState>().device.lock().unwrap().take();
                drop(device);
            }
        });
}
