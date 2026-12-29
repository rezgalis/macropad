// SPDX-License-Identifier: GPL-3.0-or-later
//! What a control does: injected keys, text and mouse input (`SendInput`), and launching programs.
//! Profile switching is handled by the engine. JSON forms are documented in app/README.md.

use std::fmt;
use std::os::windows::process::CommandExt;
use std::process::Command;

use serde::Deserialize;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL,
    MAPVK_VK_TO_VSC, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VkKeyScanW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const WHEEL_DELTA: i32 = 120;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Tap a chord, e.g. `ctrl+shift+p`.
    Keys(Chord),
    /// Hold a chord while the button is held (push-to-talk). Taps on encoder rotation.
    Hold(Chord),
    /// Type text, layout-independent.
    Text(String),
    Click(MouseButton),
    /// Wheel notches, positive is up.
    Scroll(i32),
    /// Horizontal wheel notches, positive is right.
    Hscroll(i32),
    /// Start a program directly: `"notepad.exe"` or `["notepad.exe", "file.txt"]`.
    Run(Program),
    /// Open a URL, file, folder or registered app through the shell.
    Open(String),
    /// Run a `cmd /C` command line without a window.
    Shell(String),
    /// Switch to a profile manually.
    Profile(String),
    /// Return to automatic profile selection.
    Auto,
    None,
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Action::Keys(c) => write!(f, "keys {c}"),
            Action::Hold(c) => write!(f, "hold {c}"),
            Action::Text(t) if t.chars().count() > 24 => write!(f, "text {:?}…", t.chars().take(24).collect::<String>()),
            Action::Text(t) => write!(f, "text {t:?}"),
            Action::Click(b) => write!(f, "click {b:?}"),
            Action::Scroll(n) => write!(f, "scroll {n}"),
            Action::Hscroll(n) => write!(f, "hscroll {n}"),
            Action::Run(p) => write!(f, "run {}", p.program),
            Action::Open(t) => write!(f, "open {t}"),
            Action::Shell(c) => write!(f, "shell {c}"),
            Action::Profile(p) => write!(f, "profile {p}"),
            Action::Auto => write!(f, "auto"),
            Action::None => write!(f, "none"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "ProgramSpec")]
pub struct Program {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ProgramSpec {
    One(String),
    Many(Vec<String>),
}

impl TryFrom<ProgramSpec> for Program {
    type Error = String;
    fn try_from(spec: ProgramSpec) -> Result<Self, String> {
        let mut parts = match spec {
            ProgramSpec::One(s) => vec![s],
            ProgramSpec::Many(v) => v,
        };
        if parts.is_empty() || parts[0].is_empty() {
            return Err("run needs a program".into());
        }
        let program = parts.remove(0);
        Ok(Program { program, args: parts })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    vk: u16,
    extended: bool,
}

/// Keys pressed in order and released in reverse, e.g. `ctrl+shift+p`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Chord {
    keys: Vec<Key>,
    text: String,
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl TryFrom<String> for Chord {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        let mut mods = Vec::new();
        let mut main = None;
        let mut needs_shift = false;
        for token in text.split('+').map(str::trim) {
            if token.is_empty() {
                return Err(format!("empty key in {text:?} (write \"plus\" for +)"));
            }
            let lower = token.to_lowercase();
            if let Some(m) = modifier(&lower) {
                mods.push(m);
            } else if main.is_some() {
                return Err(format!("{text:?} has more than one non-modifier key"));
            } else {
                let (key, shifted) = key(&lower).ok_or_else(|| format!("unknown key {token:?} in {text:?}"))?;
                needs_shift = shifted;
                main = Some(key);
            }
        }
        if needs_shift && !mods.iter().any(|m| [VK_SHIFT, VK_LSHIFT, VK_RSHIFT].contains(&m.vk)) {
            mods.push(Key { vk: VK_SHIFT, extended: false });
        }
        mods.dedup();
        mods.extend(main);
        Ok(Chord { keys: mods, text })
    }
}

const VK_SHIFT: u16 = 0x10;
const VK_LSHIFT: u16 = 0xA0;
const VK_RSHIFT: u16 = 0xA1;
const VK_RMENU: u16 = 0xA5;

/// Names without a side send the generic key, which Windows treats as the left one.
fn modifier(name: &str) -> Option<Key> {
    let (vk, extended) = match name {
        "ctrl" | "control" => (0x11, false),
        "shift" => (VK_SHIFT, false),
        "alt" => (0x12, false),
        "win" | "super" | "lwin" => (0x5B, true),
        "lshift" => (VK_LSHIFT, false),
        "rshift" => (VK_RSHIFT, false),
        "lctrl" => (0xA2, false),
        "rctrl" => (0xA3, true),
        "lalt" => (0xA4, false),
        "ralt" | "altgr" => (VK_RMENU, true),
        "rwin" => (0x5C, true),
        _ => return None,
    };
    Some(Key { vk, extended })
}

/// Returns the key and whether it needs shift (for punctuation on the current layout).
fn key(name: &str) -> Option<(Key, bool)> {
    let plain = |vk: u16| Some((Key { vk, extended: false }, false));
    let ext = |vk: u16| Some((Key { vk, extended: true }, false));
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return match c {
            'a'..='z' => plain(c.to_ascii_uppercase() as u16),
            '0'..='9' => plain(c as u16),
            _ => {
                // Punctuation: ask the active layout which key types it.
                let scan = unsafe { VkKeyScanW(c as u16) };
                if scan == -1 {
                    return None;
                }
                let [vk, state] = (scan as u16).to_le_bytes();
                Some((Key { vk: vk as u16, extended: false }, state & 1 != 0))
            }
        };
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        return if (1..=24).contains(&n) { plain(0x70 + n - 1) } else { None };
    }
    if let Some(n) = name.strip_prefix("num").and_then(|n| n.parse::<u16>().ok()) {
        return if n <= 9 { plain(0x60 + n) } else { None };
    }
    match name {
        "enter" | "return" => plain(0x0D),
        "esc" | "escape" => plain(0x1B),
        "tab" => plain(0x09),
        "space" => plain(0x20),
        "backspace" => plain(0x08),
        "capslock" => plain(0x14),
        "pause" => plain(0x13),
        "plus" => key("+"),
        "insert" | "ins" => ext(0x2D),
        "delete" | "del" => ext(0x2E),
        "home" => ext(0x24),
        "end" => ext(0x23),
        "pageup" | "pgup" => ext(0x21),
        "pagedown" | "pgdn" => ext(0x22),
        "left" => ext(0x25),
        "up" => ext(0x26),
        "right" => ext(0x27),
        "down" => ext(0x28),
        "printscreen" => ext(0x2C),
        "menu" | "apps" => ext(0x5D),
        "volume_mute" | "mute" => ext(0xAD),
        "volume_down" => ext(0xAE),
        "volume_up" => ext(0xAF),
        "next_track" | "next" => ext(0xB0),
        "prev_track" | "previous" | "prev" => ext(0xB1),
        "stop" => ext(0xB2),
        "play_pause" => ext(0xB3),
        _ => None,
    }
}

fn key_input(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn chord_inputs(chord: &Chord, up: bool) -> Vec<INPUT> {
    let keys: Box<dyn Iterator<Item = &Key>> =
        if up { Box::new(chord.keys.iter().rev()) } else { Box::new(chord.keys.iter()) };
    keys.map(|k| {
        let mut flags = if k.extended { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        // Many programs tell left and right modifiers apart by scan code.
        let scan = match k.vk {
            VK_LSHIFT..=VK_RMENU => unsafe { MapVirtualKeyW(k.vk as u32, MAPVK_VK_TO_VSC) as u16 },
            _ => 0,
        };
        key_input(k.vk, scan, flags)
    })
    .collect()
}

fn mouse_input(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data as _, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<(), String> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("input was blocked (the target window may be running as administrator)".into())
    }
}

pub fn press(chord: &Chord) -> Result<(), String> {
    send(&chord_inputs(chord, false))
}

pub fn release(chord: &Chord) -> Result<(), String> {
    send(&chord_inputs(chord, true))
}

fn tap(chord: &Chord) -> Result<(), String> {
    let mut inputs = chord_inputs(chord, false);
    inputs.extend(chord_inputs(chord, true));
    send(&inputs)
}

fn type_text(text: &str) -> Result<(), String> {
    let mut inputs = Vec::new();
    for c in text.chars() {
        let vk = match c {
            '\n' => 0x0D,
            '\t' => 0x09,
            _ => 0,
        };
        if vk != 0 {
            inputs.push(key_input(vk, 0, KEYBD_EVENT_FLAGS(0)));
            inputs.push(key_input(vk, 0, KEYEVENTF_KEYUP));
            continue;
        }
        let mut units = [0u16; 2];
        for unit in c.encode_utf16(&mut units) {
            inputs.push(key_input(0, *unit, KEYEVENTF_UNICODE));
            inputs.push(key_input(0, *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
    }
    send(&inputs)
}

fn click(button: MouseButton) -> Result<(), String> {
    let (down, up) = match button {
        MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    };
    send(&[mouse_input(down, 0), mouse_input(up, 0)])
}

/// Expands `%VAR%` references the way Explorer and cmd do; unknown variables stay as written.
pub fn expand_env(s: &str) -> String {
    if !s.contains('%') {
        return s.to_owned();
    }
    let src = HSTRING::from(s);
    let mut buf = vec![0u16; 512];
    loop {
        // The length includes the terminating NUL; 0 means failure.
        let len = unsafe { ExpandEnvironmentStringsW(&src, Some(&mut buf)) } as usize;
        if len == 0 {
            return s.to_owned();
        }
        if len <= buf.len() {
            return String::from_utf16_lossy(&buf[..len - 1]);
        }
        buf.resize(len, 0);
    }
}

/// Starts a program with `%VAR%`s expanded, in its own folder when given a path (like a shortcut's "Start in").
fn run(p: &Program) -> Result<(), String> {
    let program = expand_env(&p.program);
    let mut cmd = Command::new(&program);
    cmd.args(p.args.iter().map(|a| expand_env(a)));
    if let Some(dir) = std::path::Path::new(&program).parent().filter(|d| d.is_dir()) {
        cmd.current_dir(dir);
    }
    cmd.spawn().map(drop).map_err(|e| format!("{program}: {e}"))
}

/// Opens a URL, file, folder or registered app with its default handler.
pub fn open(target: &str) -> Result<(), String> {
    let result = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL) };
    // ShellExecuteW returns a value greater than 32 on success.
    if result.0 as isize > 32 { Ok(()) } else { Err(format!("could not open {target:?} (error {})", result.0 as isize)) }
}

/// Runs everything except `Profile`, `Auto` and `None`, which belong to the engine. `Hold` only presses.
pub fn perform(action: &Action) -> Result<(), String> {
    match action {
        Action::Keys(c) => tap(c),
        Action::Hold(c) => press(c),
        Action::Text(t) => type_text(t),
        Action::Click(b) => click(*b),
        Action::Scroll(n) => send(&[mouse_input(MOUSEEVENTF_WHEEL, n * WHEEL_DELTA)]),
        Action::Hscroll(n) => send(&[mouse_input(MOUSEEVENTF_HWHEEL, n * WHEEL_DELTA)]),
        Action::Run(p) => run(p),
        Action::Open(t) => open(&expand_env(t)),
        Action::Shell(c) => Command::new("cmd")
            .arg("/C")
            .raw_arg(c)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string()),
        Action::Profile(_) | Action::Auto | Action::None => Ok(()),
    }
}

/// Taps instead of holding, for controls without a release (encoder rotation).
pub fn perform_tap(action: &Action) -> Result<(), String> {
    match action {
        Action::Hold(c) => tap(c),
        other => perform(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(s: &str) -> Result<Vec<(u16, bool)>, String> {
        Chord::try_from(s.to_string()).map(|c| c.keys.iter().map(|k| (k.vk, k.extended)).collect())
    }

    #[test]
    fn parses_chords() {
        assert_eq!(chord("ctrl+c").unwrap(), [(0x11, false), (0x43, false)]);
        assert_eq!(chord("Ctrl + Shift + P").unwrap(), [(0x11, false), (0x10, false), (0x50, false)]);
        assert_eq!(chord("win+d").unwrap(), [(0x5B, true), (0x44, false)]);
        assert_eq!(chord("alt+f4").unwrap(), [(0x12, false), (0x73, false)]);
        assert_eq!(chord("f24").unwrap(), [(0x87, false)]);
        assert_eq!(chord("volume_up").unwrap(), [(0xAF, true)]);
        assert_eq!(chord("ctrl+pagedown").unwrap(), [(0x11, false), (0x22, true)]);
        assert_eq!(chord("win").unwrap(), [(0x5B, true)]);
    }

    #[test]
    fn parses_sided_modifiers() {
        for (name, key) in [
            ("lshift", (0xA0, false)),
            ("rshift", (0xA1, false)),
            ("lctrl", (0xA2, false)),
            ("rctrl", (0xA3, true)),
            ("lalt", (0xA4, false)),
            ("ralt", (0xA5, true)),
            ("altgr", (0xA5, true)),
            ("lwin", (0x5B, true)),
            ("rwin", (0x5C, true)),
        ] {
            assert_eq!(chord(name).unwrap(), [key], "{name}");
            assert_eq!(chord(&format!("{name}+c")).unwrap(), [key, (0x43, false)], "{name}+c");
        }
    }

    #[test]
    fn shifted_punctuation_adds_shift_only_when_missing() {
        // Whichever key types "?" on this layout, an explicit shift is the only one pressed.
        for shift in [("shift", 0x10), ("lshift", 0xA0), ("rshift", 0xA1)] {
            let keys = chord(&format!("{}+ctrl+?", shift.0)).unwrap();
            assert_eq!(keys.len(), 3);
            assert_eq!(keys[..2], [(shift.1, false), (0x11, false)]);
        }
    }

    #[test]
    fn sided_modifiers_carry_scan_codes() {
        let scans = |s: &str| -> Vec<u16> {
            let chord = Chord::try_from(s.to_string()).unwrap();
            chord_inputs(&chord, false).iter().map(|i| unsafe { i.Anonymous.ki.wScan }).collect()
        };
        assert_eq!(scans("lshift+rshift"), [0x2A, 0x36]);
        assert_eq!(scans("rctrl+c"), [0x1D, 0]);
        assert_eq!(scans("ralt"), [0x38]);
        assert_eq!(scans("ctrl+c"), [0, 0]);
    }

    #[test]
    fn rejects_bad_chords() {
        assert!(chord("ctrl+").is_err());
        assert!(chord("ctrl+nope").is_err());
        assert!(chord("a+b").is_err());
        assert!(chord("f25").is_err());
    }

    #[test]
    fn expands_environment_variables() {
        let windir = std::env::var("SystemRoot").unwrap();
        assert_eq!(expand_env(r"%SystemRoot%\notepad.exe"), format!(r"{windir}\notepad.exe"));
        assert_eq!(expand_env("%MACROPAD_SURELY_UNSET%"), "%MACROPAD_SURELY_UNSET%");
        assert_eq!(expand_env("no vars"), "no vars");
        let long = format!("%SystemRoot%{}", "x".repeat(2000)); // longer than the first buffer
        assert_eq!(expand_env(&long), format!("{windir}{}", "x".repeat(2000)));
    }

    #[test]
    fn parses_actions() {
        let a: Vec<Action> = serde_json::from_str(
            r#"[{"keys":"ctrl+v"}, {"text":"hi"}, {"scroll":-3}, {"run":["notepad.exe","a.txt"]},
                {"run":"calc.exe"}, {"profile":"Teams"}, "auto", "none", {"click":"middle"}]"#,
        )
        .unwrap();
        assert_eq!(a[2], Action::Scroll(-3));
        assert_eq!(a[3], Action::Run(Program { program: "notepad.exe".into(), args: vec!["a.txt".into()] }));
        assert_eq!(a[4], Action::Run(Program { program: "calc.exe".into(), args: vec![] }));
        assert_eq!(a[6], Action::Auto);
        assert_eq!(a[8], Action::Click(MouseButton::Middle));
        assert!(serde_json::from_str::<Action>(r#"{"run":[]}"#).is_err());
    }
}
