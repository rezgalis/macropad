// SPDX-License-Identifier: GPL-3.0-or-later
//! Picks the profile for the foreground window: the first matching rule wins, otherwise the default profile.

use std::fmt;

use chrono::{NaiveTime, Weekday};
use regex::Regex;

/// What the rules look at.
pub struct Context<'a> {
    pub exe: &'a str,
    pub title: &'a str,
    pub weekday: Weekday,
    pub time: NaiveTime,
}

#[derive(Debug)]
pub struct Rule {
    /// Index into `Config::profiles`.
    pub profile: usize,
    /// Normalised with [`normalize_exe`]; empty matches any exe.
    pub exe: Vec<String>,
    /// Case-insensitive.
    pub title: Option<Regex>,
    pub time: Option<TimeWindow>,
    /// Empty matches any day.
    pub days: Vec<Weekday>,
}

/// `start <= t < end`; when `end <= start` the window crosses midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeWindow {
    pub start: NaiveTime,
    pub end: NaiveTime,
}

impl TimeWindow {
    pub fn contains(&self, t: NaiveTime) -> bool {
        if self.start < self.end {
            self.start <= t && t < self.end
        } else {
            t >= self.start || t < self.end
        }
    }
}

impl fmt::Display for TimeWindow {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}-{}", self.start.format("%H:%M"), self.end.format("%H:%M"))
    }
}

/// `C:\...\Code.exe`, `Code.exe` and `code` all become `code`.
pub fn normalize_exe(exe: &str) -> String {
    let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_lowercase();
    name.strip_suffix(".exe").map(str::to_owned).unwrap_or(name)
}

impl Rule {
    pub fn matches(&self, ctx: &Context) -> bool {
        (self.exe.is_empty() || self.exe.contains(&normalize_exe(ctx.exe)))
            && self.title.as_ref().is_none_or(|re| re.is_match(ctx.title))
            && self.time.is_none_or(|w| w.contains(ctx.time))
            && (self.days.is_empty() || self.days.contains(&ctx.weekday))
    }

    /// Short description for the status panel, e.g. `code, title /PR/, 09:00-17:00`.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if !self.exe.is_empty() {
            parts.push(self.exe.join(" | "));
        }
        if let Some(re) = &self.title {
            parts.push(format!("title /{re}/"));
        }
        if let Some(w) = &self.time {
            parts.push(w.to_string());
        }
        if !self.days.is_empty() {
            parts.push(self.days.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(" "));
        }
        if parts.is_empty() { "always".into() } else { parts.join(", ") }
    }
}

/// Index of the first matching rule.
pub fn resolve(rules: &[Rule], ctx: &Context) -> Option<usize> {
    rules.iter().position(|r| r.matches(ctx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use regex::RegexBuilder;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn rule(profile: usize) -> Rule {
        Rule { profile, exe: vec![], title: None, time: None, days: vec![] }
    }

    fn ctx<'a>(exe: &'a str, title: &'a str) -> Context<'a> {
        Context { exe, title, weekday: Weekday::Wed, time: t(12, 0) }
    }

    #[test]
    fn normalises_exe() {
        assert_eq!(normalize_exe(r"C:\Program Files\Microsoft VS Code\Code.exe"), "code");
        assert_eq!(normalize_exe("Code.EXE"), "code");
        assert_eq!(normalize_exe("ms-teams"), "ms-teams");
    }

    #[test]
    fn first_match_wins() {
        let rules = vec![
            Rule { exe: vec!["code".into()], ..rule(1) },
            Rule { exe: vec!["code".into(), "chrome".into()], ..rule(2) },
        ];
        assert_eq!(resolve(&rules, &ctx("Code.exe", "")), Some(0));
        assert_eq!(resolve(&rules, &ctx("chrome.exe", "")), Some(1));
        assert_eq!(resolve(&rules, &ctx("notepad.exe", "")), None);
    }

    #[test]
    fn title_is_case_insensitive_regex() {
        let re = RegexBuilder::new("meeting|call").case_insensitive(true).build().unwrap();
        let rules = vec![Rule { title: Some(re), ..rule(0) }];
        assert_eq!(resolve(&rules, &ctx("ms-teams.exe", "Weekly Meeting | Teams")), Some(0));
        assert_eq!(resolve(&rules, &ctx("ms-teams.exe", "Chat | Teams")), None);
    }

    #[test]
    fn time_windows() {
        let day = TimeWindow { start: t(9, 0), end: t(17, 30) };
        assert!(day.contains(t(9, 0)) && day.contains(t(17, 29)));
        assert!(!day.contains(t(17, 30)) && !day.contains(t(8, 59)));
        let night = TimeWindow { start: t(22, 0), end: t(6, 0) };
        assert!(night.contains(t(23, 0)) && night.contains(t(5, 59)));
        assert!(!night.contains(t(12, 0)));
    }

    #[test]
    fn days_and_time_combine() {
        let rules = vec![Rule {
            days: vec![Weekday::Sat, Weekday::Sun],
            time: Some(TimeWindow { start: t(10, 0), end: t(14, 0) }),
            ..rule(0)
        }];
        let mut c = ctx("x.exe", "");
        assert_eq!(resolve(&rules, &c), None); // Wednesday
        c.weekday = Weekday::Sat;
        assert_eq!(resolve(&rules, &c), Some(0));
        c.time = t(15, 0);
        assert_eq!(resolve(&rules, &c), None);
    }

    #[test]
    fn describes_rules() {
        assert_eq!(rule(0).describe(), "always");
        let r = Rule { exe: vec!["code".into()], days: vec![Weekday::Mon], ..rule(0) };
        assert_eq!(r.describe(), "code, Mon");
    }
}
