// SPDX-License-Identifier: GPL-3.0-or-later
//! Profiles and rules from `%APPDATA%\macropad\config.json`. The format is documented in app/README.md.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::{NaiveTime, Weekday};
use regex::RegexBuilder;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use crate::actions::Action;
use crate::protocol::{Effect, Leds, MAX_KEYS};
use crate::resolver::{Rule, TimeWindow, normalize_exe};

/// Written on first run, and used when the file on disk is broken at startup.
pub const DEFAULT_CONFIG: &str = include_str!("default_config.json");

/// A profile's control slots, in `Profile::controls` order. A pad with fewer keys ignores the higher buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Button1,
    Button2,
    Button3,
    Button4,
    Button5,
    Button6,
    EncoderPress,
    EncoderCw,
    EncoderCcw,
}

const CONTROLS: usize = 9;

impl Control {
    /// The key controls, in key order.
    pub const BUTTONS: [Control; MAX_KEYS] =
        [Control::Button1, Control::Button2, Control::Button3, Control::Button4, Control::Button5, Control::Button6];

    pub fn name(self) -> &'static str {
        match self {
            Control::Button1 => "button 1",
            Control::Button2 => "button 2",
            Control::Button3 => "button 3",
            Control::Button4 => "button 4",
            Control::Button5 => "button 5",
            Control::Button6 => "button 6",
            Control::EncoderPress => "encoder press",
            Control::EncoderCw => "encoder clockwise",
            Control::EncoderCcw => "encoder counter-clockwise",
        }
    }
}

#[derive(Debug)]
pub struct Profile {
    pub name: String,
    pub colour: [u8; 3],
    pub effect: Effect,
    controls: [Vec<Action>; CONTROLS],
}

impl Profile {
    pub fn actions(&self, control: Control) -> &[Action] {
        &self.controls[control as usize]
    }
}

/// How long a manual profile choice lasts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(tag = "until", rename_all = "snake_case")]
pub enum OverridePolicy {
    /// Until the foreground app (exe) changes.
    #[default]
    AppChange,
    /// Until switched back to automatic.
    Pinned,
    Timeout { minutes: u32 },
}

#[derive(Debug)]
pub struct Config {
    /// Percent applied to profile colours before they go to the pad.
    pub brightness: u8,
    pub override_policy: OverridePolicy,
    pub default_profile: usize,
    pub profiles: Vec<Profile>,
    pub rules: Vec<Rule>,
}

impl Config {
    pub fn profile_index(&self, name: &str) -> Option<usize> {
        self.profiles.iter().position(|p| p.name == name)
    }

    pub fn leds(&self, profile: usize) -> Leds {
        let p = &self.profiles[profile];
        let scale = |c: u8| (c as u16 * self.brightness as u16 / 100) as u8;
        Leds { rgb: [p.colour.map(scale); MAX_KEYS], effect: p.effect }
    }

    pub fn parse(text: &str) -> Result<Config, String> {
        let de = &mut serde_json::Deserializer::from_str(text);
        let file: File = serde_path_to_error::deserialize(de).map_err(|e| {
            let path = e.path().to_string();
            if path == "." { e.inner().to_string() } else { format!("{path}: {}", e.inner()) }
        })?;
        file.validate()
    }

    pub fn load(path: &Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Config::parse(&text)
    }
}

/// `%APPDATA%\macropad\config.json`
pub fn default_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| ".".into());
    base.join("macropad").join("config.json")
}

/// Writes the starter config if there is no config yet.
pub fn ensure_exists(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, DEFAULT_CONFIG)
}

// ---- file format ----

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default = "default_brightness")]
    brightness: u8,
    #[serde(default)]
    r#override: OverridePolicy,
    default_profile: String,
    profiles: Vec<FileProfile>,
    #[serde(default)]
    rules: Vec<FileRule>,
}

fn default_brightness() -> u8 {
    15
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileProfile {
    name: String,
    colour: Colour,
    #[serde(default)]
    effect: FileEffect,
    #[serde(default)]
    controls: FileControls,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileControls {
    #[serde(default)]
    button1: Binding,
    #[serde(default)]
    button2: Binding,
    #[serde(default)]
    button3: Binding,
    #[serde(default)]
    button4: Binding,
    #[serde(default)]
    button5: Binding,
    #[serde(default)]
    button6: Binding,
    #[serde(default)]
    encoder_press: Binding,
    #[serde(default)]
    encoder_cw: Binding,
    #[serde(default)]
    encoder_ccw: Binding,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FileEffect {
    #[default]
    Solid,
    Blink,
    Pulse,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRule {
    profile: String,
    #[serde(default)]
    exe: OneOrMany,
    title: Option<String>,
    time: Option<FileTime>,
    #[serde(default)]
    days: Vec<Day>,
}

/// One action, or a list run in order.
#[derive(Default)]
struct Binding(Vec<Action>);

impl<'de> Deserialize<'de> for Binding {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // Decide on the JSON shape first, so errors name the real problem instead of "no variant matched".
        let value = serde_json::Value::deserialize(d)?;
        let actions = if value.is_array() {
            serde_json::from_value(value)
        } else {
            serde_json::from_value(value).map(|a| vec![a])
        };
        actions.map(Binding).map_err(D::Error::custom)
    }
}

#[derive(Default, Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    #[default]
    None,
    One(String),
    Many(Vec<String>),
}

struct Colour([u8; 3]);

impl<'de> Deserialize<'de> for Colour {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let hex = s.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii());
        let parse = |h: &str| -> Option<[u8; 3]> {
            Some([
                u8::from_str_radix(&h[0..2], 16).ok()?,
                u8::from_str_radix(&h[2..4], 16).ok()?,
                u8::from_str_radix(&h[4..6], 16).ok()?,
            ])
        };
        hex.and_then(parse).map(Colour).ok_or_else(|| D::Error::custom(format!("expected a colour like \"#ff8000\", got {s:?}")))
    }
}

struct FileTime(TimeWindow);

impl<'de> Deserialize<'de> for FileTime {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let parse = |t: &str| NaiveTime::parse_from_str(t.trim(), "%H:%M").ok();
        s.split_once('-')
            .and_then(|(a, b)| Some(TimeWindow { start: parse(a)?, end: parse(b)? }))
            .map(FileTime)
            .ok_or_else(|| D::Error::custom(format!("expected a time window like \"09:00-17:30\", got {s:?}")))
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Day {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl From<Day> for Weekday {
    fn from(d: Day) -> Weekday {
        match d {
            Day::Mon => Weekday::Mon,
            Day::Tue => Weekday::Tue,
            Day::Wed => Weekday::Wed,
            Day::Thu => Weekday::Thu,
            Day::Fri => Weekday::Fri,
            Day::Sat => Weekday::Sat,
            Day::Sun => Weekday::Sun,
        }
    }
}

impl File {
    fn validate(self) -> Result<Config, String> {
        if self.brightness > 100 {
            return Err(format!("brightness: must be 0..100, got {}", self.brightness));
        }
        if self.r#override == (OverridePolicy::Timeout { minutes: 0 }) {
            return Err("override.minutes: must be at least 1".into());
        }
        if self.profiles.is_empty() {
            return Err("profiles: at least one profile is needed".into());
        }
        let mut names = HashSet::new();
        for (i, p) in self.profiles.iter().enumerate() {
            if !names.insert(p.name.as_str()) {
                return Err(format!("profiles[{i}].name: {:?} is used twice", p.name));
            }
        }
        let index = |name: &str, at: String| {
            self.profiles.iter().position(|p| p.name == name).ok_or_else(|| format!("{at}: no profile named {name:?}"))
        };
        let default_profile = index(&self.default_profile, "default_profile".into())?;

        let mut rules = Vec::new();
        for (i, r) in self.rules.iter().enumerate() {
            let exe = match &r.exe {
                OneOrMany::None => vec![],
                OneOrMany::One(e) => vec![normalize_exe(e)],
                OneOrMany::Many(v) => v.iter().map(|e| normalize_exe(e)).collect(),
            };
            let title = match &r.title {
                Some(t) => Some(
                    RegexBuilder::new(t)
                        .case_insensitive(true)
                        .build()
                        .map_err(|e| format!("rules[{i}].title: {e}"))?,
                ),
                None => None,
            };
            rules.push(Rule {
                profile: index(&r.profile, format!("rules[{i}].profile"))?,
                exe,
                title,
                time: r.time.as_ref().map(|t| t.0),
                days: r.days.iter().map(|d| (*d).into()).collect(),
            });
        }

        let mut profiles = Vec::new();
        for (i, p) in self.profiles.iter().enumerate() {
            let c = &p.controls;
            // Same order as `Control`
            let slots = [
                &c.button1,
                &c.button2,
                &c.button3,
                &c.button4,
                &c.button5,
                &c.button6,
                &c.encoder_press,
                &c.encoder_cw,
                &c.encoder_ccw,
            ];
            for action in slots.iter().flat_map(|b| &b.0) {
                if let Action::Profile(name) = action {
                    index(name, format!("profiles[{i}].controls"))?;
                }
            }
            profiles.push(Profile {
                name: p.name.clone(),
                colour: p.colour.0,
                effect: match p.effect {
                    FileEffect::Solid => Effect::Solid,
                    FileEffect::Blink => Effect::Blink,
                    FileEffect::Pulse => Effect::Pulse,
                },
                controls: slots.map(|b| b.0.clone()),
            });
        }
        Ok(Config { brightness: self.brightness, override_policy: self.r#override, default_profile, profiles, rules })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let c = Config::parse(DEFAULT_CONFIG).unwrap();
        assert_eq!(c.profiles[c.default_profile].name, "Default");
        assert_eq!(c.rules.len(), 3);
        assert_eq!(c.rules[1].exe, ["chrome", "msedge", "firefox"]);
        // brightness 15%: #ffb060 -> 38, 26, 14
        assert_eq!(c.leds(0).rgb[0], [38, 26, 14]);
    }

    #[test]
    fn six_buttons_have_their_own_slots() {
        let c = Config::parse(
            r##"{"default_profile":"A","profiles":[{"name":"A","colour":"#000000",
                "controls":{"button4":{"keys":"ctrl+x"},"button6":"auto","encoder_ccw":{"keys":"f5"}}}]}"##,
        )
        .unwrap();
        let p = &c.profiles[0];
        assert_eq!(p.actions(Control::Button4).len(), 1);
        assert_eq!(p.actions(Control::Button6), [Action::Auto]);
        assert!(p.actions(Control::Button5).is_empty());
        assert_eq!(p.actions(Control::EncoderCcw).len(), 1); // slots after the buttons did not shift
        for (i, control) in Control::BUTTONS.iter().enumerate() {
            assert_eq!(control.name(), format!("button {}", i + 1));
        }
        // the starter config binds the extra keys of its first profile
        let d = Config::parse(DEFAULT_CONFIG).unwrap();
        assert!(!d.profiles[0].actions(Control::Button6).is_empty());
    }

    #[test]
    fn leds_cover_every_key() {
        let c = Config::parse(DEFAULT_CONFIG).unwrap();
        assert!(c.leds(0).rgb.iter().all(|rgb| *rgb == [38, 26, 14]));
    }

    #[test]
    fn override_policy() {
        let cfg = |o: &str| format!(r##"{{{o}"default_profile":"A","profiles":[{{"name":"A","colour":"#000000"}}]}}"##);
        assert_eq!(Config::parse(&cfg("")).unwrap().override_policy, OverridePolicy::AppChange);
        let c = Config::parse(&cfg(r#""override":{"until":"timeout","minutes":30},"#)).unwrap();
        assert_eq!(c.override_policy, OverridePolicy::Timeout { minutes: 30 });
        let c = Config::parse(&cfg(r#""override":{"until":"pinned"},"#)).unwrap();
        assert_eq!(c.override_policy, OverridePolicy::Pinned);
        assert!(Config::parse(&cfg(r#""override":{"until":"timeout","minutes":0},"#)).is_err());
        assert!(Config::parse(&cfg(r#""override":{"until":"never"},"#)).is_err());
    }

    #[test]
    fn single_action_or_list() {
        let c = Config::parse(
            r##"{"default_profile":"A","profiles":[{"name":"A","colour":"#000000",
                "controls":{"button1":[{"keys":"ctrl+a"},{"keys":"ctrl+c"}],"button2":"auto"}}]}"##,
        )
        .unwrap();
        assert_eq!(c.profiles[0].actions(Control::Button1).len(), 2);
        assert_eq!(c.profiles[0].actions(Control::Button2), [Action::Auto]);
        assert!(c.profiles[0].actions(Control::EncoderCw).is_empty());
    }

    fn err(json: &str) -> String {
        Config::parse(json).unwrap_err()
    }

    #[test]
    fn errors_name_the_problem() {
        let base = |rest: &str| format!(r##"{{"default_profile":"A","profiles":[{{"name":"A","colour":"#000000"{rest}}}]"##);
        let e = err(&(base(r#","controls":{"button2":{"keys":"ctrl+nope"}}"#) + "}"));
        assert!(e.starts_with("profiles[0].controls.button2") && e.contains("unknown key"), "{e}");
        let e = err(&(base("") + r#","rules":[{"profile":"B"}]}"#));
        assert_eq!(e, "rules[0].profile: no profile named \"B\"");
        let e = err(&(base("") + r#","rules":[{"profile":"A","time":"9-5"}]}"#));
        assert!(e.contains("time window"), "{e}");
        let e = err(&(base(r#","controls":{"button1":{"profile":"Z"}}"#) + "}"));
        assert!(e.contains("no profile named \"Z\""), "{e}");
        let e = err(r##"{"default_profile":"A","profiles":[{"name":"A","colour":"orange"}]}"##);
        assert!(e.contains("#ff8000"), "{e}");
        let e = err(r##"{"default_profile":"A","profiles":[{"name":"A","colour":"#000000","colour2":1}]}"##);
        assert!(e.contains("colour2"), "{e}");
    }
}
