// SPDX-License-Identifier: GPL-3.0-or-later
//! The profile engine: owns the config, follows the foreground window, picks the profile, sets the pad's LEDs
//! and runs the actions for pad input. Runs on its own thread and reacts to [`Msg`]s.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Datelike, Local, TimeDelta};
use serde::Serialize;

use crate::actions::{self, Action, Chord};
use crate::config::{Config, Control, DEFAULT_CONFIG, OverridePolicy};
use crate::foreground::Window;
use crate::gestures::{EncoderGesture, Release};
use crate::protocol::{Button, Effect, Event, Input, Leds, MAX_KEYS};
use crate::resolver::{self, Context, normalize_exe};

/// How often time rules, override expiry and the config file are checked when nothing else happens.
const TICK: Duration = Duration::from_secs(1);
/// How long a colour preview from the UI stays on the pad after the last change.
const COLOUR_PREVIEW_FOR: Duration = Duration::from_millis(1500);

pub enum Msg {
    Pad(Event),
    /// The pad went away: release anything held, since its release events will never come.
    PadLost,
    Foreground(Window),
    /// Manual profile choice from the tray or window; `None` returns to automatic.
    SetManual(Option<String>),
    /// Show a colour on the pad for a moment (colour picker preview), at `brightness` percent.
    Preview { colour: [u8; 3], brightness: u8 },
    /// Check the config file now (after the app saved it).
    Reload,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    pub profile: String,
    /// Unscaled profile colour, for display.
    pub colour: [u8; 3],
    /// Why this profile, e.g. "rule 2 (code)", "default", "manual until you leave Code.exe".
    pub reason: String,
    pub manual: bool,
    pub profiles: Vec<String>,
    pub exe: String,
    pub title: String,
    pub config_path: String,
    pub config_error: Option<String>,
    /// Goes up on every successful config (re)load, so editors know to refresh.
    pub config_version: u32,
}

pub struct Outputs {
    pub set_leds: Box<dyn Fn(Leds) + Send>,
    pub status: Box<dyn Fn(&Status) + Send>,
    pub log: Box<dyn Fn(String) + Send>,
}

/// Handle to the engine thread. Dropping it releases held keys and stops the thread.
pub struct Engine {
    tx: Sender<Msg>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// `tx`/`rx` are one channel, created by the caller so other threads can hold senders before the engine starts.
    pub fn start(tx: Sender<Msg>, rx: Receiver<Msg>, config_path: PathBuf, out: Outputs) -> Self {
        let thread = thread::Builder::new()
            .name("engine".into())
            .spawn(move || State::new(config_path, out).run(rx))
            .expect("spawn engine thread");
        Self { tx, thread: Some(thread) }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A manual profile choice; how long it lasts depends on the config's override policy.
struct Manual {
    profile: String,
    since: DateTime<Local>,
    /// Foreground exe when it was chosen, for `OverridePolicy::AppChange`.
    exe: String,
}

struct State {
    path: PathBuf,
    config: Config,
    config_mtime: Option<SystemTime>,
    config_error: Option<String>,
    config_version: u32,
    window: Window,
    manual: Option<Manual>,
    gesture: EncoderGesture,
    /// Profile shown while the encoder is held and turned.
    gesture_preview: Option<usize>,
    colour_preview: Option<(Leds, Instant)>,
    /// Chords held by `hold` actions, per button (keys in pad order, then the encoder), released on button release.
    holds: [Vec<Chord>; MAX_KEYS + 1],
    last_leds: Option<Leds>,
    last_status: Option<Status>,
    out: Outputs,
}

impl State {
    fn new(path: PathBuf, out: Outputs) -> Self {
        let config_mtime = mtime(&path);
        let (config, config_error) = match Config::load(&path) {
            Ok(c) => (c, None),
            Err(e) => (Config::parse(DEFAULT_CONFIG).expect("built-in config is valid"), Some(e)),
        };
        State {
            path,
            config,
            config_mtime,
            config_error,
            config_version: 0,
            window: Window::default(),
            manual: None,
            gesture: EncoderGesture::default(),
            gesture_preview: None,
            colour_preview: None,
            holds: Default::default(),
            last_leds: None,
            last_status: None,
            out,
        }
    }

    fn log(&self, line: String) {
        (self.out.log)(line);
    }

    fn run(mut self, rx: Receiver<Msg>) {
        if let Some(e) = &self.config_error {
            self.log(format!("config error, using the built-in config: {e}"));
        }
        self.refresh();
        loop {
            let timeout = match self.colour_preview {
                Some((_, until)) => until.saturating_duration_since(Instant::now()).min(TICK),
                None => TICK,
            };
            match rx.recv_timeout(timeout) {
                Ok(Msg::Pad(event)) => {
                    self.refresh(); // act on the profile that is current right now
                    self.on_input(event);
                }
                Ok(Msg::PadLost) => {
                    self.release_holds();
                    self.gesture.cancel();
                    self.gesture_preview = None;
                }
                Ok(Msg::Foreground(window)) => self.window = window,
                Ok(Msg::SetManual(profile)) => self.set_manual(profile),
                Ok(Msg::Preview { colour, brightness }) => {
                    let leds = Leds::solid(colour.map(|c| (c as u16 * brightness.min(100) as u16 / 100) as u8));
                    self.colour_preview = Some((leds, Instant::now() + COLOUR_PREVIEW_FOR));
                }
                Ok(Msg::Reload) => self.config_mtime = None,
                Ok(Msg::Quit) | Err(RecvTimeoutError::Disconnected) => {
                    self.release_holds();
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            if self.colour_preview.is_some_and(|(_, until)| Instant::now() >= until) {
                self.colour_preview = None;
            }
            self.reload_if_changed();
            self.refresh();
        }
    }

    fn reload_if_changed(&mut self) {
        let mtime = mtime(&self.path);
        if mtime == self.config_mtime {
            return;
        }
        self.config_mtime = mtime;
        match Config::load(&self.path) {
            Ok(config) => {
                self.config = config;
                self.config_error = None;
                self.config_version += 1;
                self.log("config reloaded".into());
            }
            Err(e) => {
                self.log(format!("config error, keeping the previous config: {e}"));
                self.config_error = Some(e);
            }
        }
    }

    fn set_manual(&mut self, profile: Option<String>) {
        match profile {
            Some(name) if self.config.profile_index(&name).is_some() => {
                self.log(format!("profile: {name} (manual)"));
                let exe = normalize_exe(&self.window.exe);
                self.manual = Some(Manual { profile: name, since: Local::now(), exe });
            }
            Some(name) => self.log(format!("profile: no profile named {name:?}")),
            None => {
                if self.manual.take().is_some() {
                    self.log("profile: automatic".into());
                }
            }
        }
    }

    /// Ends the manual choice when the override policy says so, or when its profile was removed from the config.
    fn expire_manual(&mut self) {
        let Some(m) = &self.manual else { return };
        let ended = match self.config.override_policy {
            _ if self.config.profile_index(&m.profile).is_none() => Some("its profile was removed"),
            OverridePolicy::AppChange if normalize_exe(&self.window.exe) != m.exe => Some("the app changed"),
            OverridePolicy::Timeout { minutes } if Local::now() >= m.since + TimeDelta::minutes(minutes as i64) => {
                Some("the timeout passed")
            }
            _ => None,
        };
        if let Some(why) = ended {
            self.log(format!("profile: automatic again ({why})"));
            self.manual = None;
        }
    }

    /// The rule-based choice, ignoring any manual override.
    fn resolve_auto(&self) -> (usize, String) {
        let now = Local::now();
        let ctx = Context { exe: &self.window.exe, title: &self.window.title, weekday: now.weekday(), time: now.time() };
        match resolver::resolve(&self.config.rules, &ctx) {
            Some(i) => {
                let rule = &self.config.rules[i];
                (rule.profile, format!("rule {} ({})", i + 1, rule.describe()))
            }
            None => (self.config.default_profile, "default".into()),
        }
    }

    fn resolve(&self) -> (usize, String) {
        let manual = self.manual.as_ref().and_then(|m| Some((m, self.config.profile_index(&m.profile)?)));
        let Some((m, i)) = manual else { return self.resolve_auto() };
        let reason = match self.config.override_policy {
            OverridePolicy::AppChange if m.exe.is_empty() => "manual until the app changes".into(),
            OverridePolicy::AppChange => format!("manual until you leave {}", m.exe),
            OverridePolicy::Pinned => "manual (pinned)".into(),
            OverridePolicy::Timeout { minutes } => {
                format!("manual until {}", (m.since + TimeDelta::minutes(minutes as i64)).format("%H:%M"))
            }
        };
        (i, reason)
    }

    /// Re-picks the profile and pushes LEDs and status if they changed.
    fn refresh(&mut self) {
        self.expire_manual();
        let (profile, reason) = self.resolve();
        let leds = if let Some(p) = self.gesture_preview {
            Leds { effect: Effect::Blink, ..self.config.leds(p) }
        } else if let Some((leds, _)) = self.colour_preview {
            leds
        } else {
            self.config.leds(profile)
        };
        if self.last_leds != Some(leds) {
            (self.out.set_leds)(leds);
            self.last_leds = Some(leds);
        }
        let p = &self.config.profiles[profile];
        let status = Status {
            profile: p.name.clone(),
            colour: p.colour,
            reason,
            manual: self.manual.is_some(),
            profiles: self.config.profiles.iter().map(|p| p.name.clone()).collect(),
            exe: self.window.exe.clone(),
            title: self.window.title.clone(),
            config_path: self.path.display().to_string(),
            config_error: self.config_error.clone(),
            config_version: self.config_version,
        };
        if self.last_status.as_ref() != Some(&status) {
            (self.out.status)(&status);
            self.last_status = Some(status);
        }
    }

    fn on_input(&mut self, event: Event) {
        match event.input {
            Input::Press { button: Button::Encoder } => self.gesture.press(),
            Input::Release { button: Button::Encoder } => match self.gesture.release() {
                Some(Release::Click) => self.run_actions(Control::EncoderPress, None),
                Some(Release::Commit(i)) => self.commit_gesture(i),
                None => {}
            },
            Input::Press { button } => {
                if let Some(control) = control_for(button) {
                    self.run_actions(control, Some(button));
                }
            }
            Input::Release { button } => self.release_button(button),
            Input::Rotate { delta } => {
                let (current, _) = self.resolve();
                if let Some(p) = self.gesture.rotate(delta, current, self.config.profiles.len()) {
                    self.gesture_preview = Some(p);
                    self.log(format!("preview: {}", self.config.profiles[p].name));
                } else {
                    let control = if delta > 0 { Control::EncoderCw } else { Control::EncoderCcw };
                    self.run_actions(control, None);
                }
            }
        }
        self.refresh();
    }

    /// Hold-and-rotate ended on profile `i`: picking what the rules would choose anyway means "automatic".
    fn commit_gesture(&mut self, i: usize) {
        self.gesture_preview = None;
        if i == self.resolve_auto().0 {
            self.manual = None;
            self.log(format!("profile: {} (automatic)", self.config.profiles[i].name));
        } else {
            self.set_manual(Some(self.config.profiles[i].name.clone()));
        }
    }

    /// `button` is `None` for controls without a release (encoder rotation and click): holds become taps.
    fn run_actions(&mut self, control: Control, button: Option<Button>) {
        let (profile, _) = self.resolve();
        let actions = self.config.profiles[profile].actions(control).to_vec();
        if actions.is_empty() {
            self.log(format!("{}: nothing bound", control.name()));
        }
        for action in &actions {
            let result = match (action, button) {
                (Action::Profile(name), _) => {
                    self.set_manual(Some(name.clone()));
                    Ok(())
                }
                (Action::Auto, _) => {
                    self.set_manual(None);
                    Ok(())
                }
                (Action::Hold(chord), Some(b)) => {
                    let r = actions::press(chord);
                    if r.is_ok() {
                        self.holds[button_index(b)].push(chord.clone());
                    }
                    r
                }
                (_, Some(_)) => actions::perform(action),
                (_, None) => actions::perform_tap(action),
            };
            match result {
                Ok(()) => self.log(format!("{}: {action}", control.name())),
                Err(e) => self.log(format!("{}: {action} failed: {e}", control.name())),
            }
        }
    }

    fn release_button(&mut self, button: Button) {
        for chord in self.holds[button_index(button)].drain(..).rev() {
            let _ = actions::release(&chord);
        }
    }

    fn release_holds(&mut self) {
        for hold in &mut self.holds {
            for chord in hold.drain(..).rev() {
                let _ = actions::release(&chord);
            }
        }
    }
}

/// The profile slot for a button; `None` for a key this app has no slot for.
fn control_for(button: Button) -> Option<Control> {
    match button {
        Button::Key(k) => Control::BUTTONS.get(k as usize).copied(),
        Button::Encoder => Some(Control::EncoderPress),
    }
}

/// Index into `State::holds`; keys beyond the last slot share the encoder's, which nothing is ever held on.
fn button_index(button: Button) -> usize {
    match button {
        Button::Key(k) => (k as usize).min(MAX_KEYS),
        Button::Encoder => MAX_KEYS,
    }
}

fn mtime(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}
