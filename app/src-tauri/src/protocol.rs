// SPDX-License-Identifier: GPL-3.0-or-later
//! Host link wire format. `docs/protocol.md` is the source of truth; keep this file in step with it.

use serde::Serialize;

pub const VID: u16 = 0x1209;
pub const PID: u16 = 0xC55D;
pub const USAGE_PAGE: u16 = 0xFF00;
/// Report ID plus the 15-byte payload.
pub const REPORT_LEN: usize = 16;
/// Firmware older than this (bcdDevice) speaks the three-key layout.
pub const MIN_FIRMWARE: u16 = 0x0210;
/// Most keys a pad can have. Pads report their own count with `INFO`.
pub const MAX_KEYS: usize = 6;
/// The pad needs this long to handle one OUT report before the next one arrives.
pub const MIN_WRITE_GAP_MS: u64 = 15;

const REPORT_ID: u8 = 3;
const CMD_HEARTBEAT: u8 = 0x01;
const CMD_SET_LEDS: u8 = 0x02;
const CMD_RELEASE: u8 = 0x03;
const CMD_GET_INFO: u8 = 0x04;
const EVT_EVENT: u8 = 0x01;
const EVT_INFO: u8 = 0x02;
const CTRL_ENC_BTN: u8 = 0x10;
const CTRL_ENC_ROT: u8 = 0x11;
const LEDS_PER_REPORT: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    /// Key number from 0, in the pad's own order.
    Key(u8),
    Encoder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Input {
    Press { button: Button },
    Release { button: Button },
    /// +1 per clockwise detent, -1 per counter-clockwise detent.
    Rotate { delta: i8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Event {
    pub input: Input,
    /// Buttons held in host mode after this event: bit 0..6 keys 1..7, bit 7 the encoder button.
    pub held: u8,
    pub seq: u8,
}

/// What the pad is: reported by `GET_INFO`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Info {
    pub keys: u8,
    pub leds: u8,
}

/// Anything the pad sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Incoming {
    Event(Event),
    Info(Info),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Solid = 0,
    Blink = 1,
    Pulse = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leds {
    /// R, G, B per LED, in key order; a pad uses the first `keys` of them. Raw PWM: values up to about 40 suit a desk.
    pub rgb: [[u8; 3]; MAX_KEYS],
    pub effect: Effect,
}

impl Leds {
    pub fn solid(rgb: [u8; 3]) -> Self {
        Self { rgb: [rgb; MAX_KEYS], effect: Effect::Solid }
    }
}

fn command(cmd: u8) -> [u8; REPORT_LEN] {
    let mut report = [0; REPORT_LEN];
    report[0] = REPORT_ID;
    report[1] = cmd;
    report
}

#[allow(dead_code)] // the app keeps the pad alive with SET_LEDS, see device.rs
pub fn heartbeat() -> [u8; REPORT_LEN] {
    command(CMD_HEARTBEAT)
}

pub fn get_info() -> [u8; REPORT_LEN] {
    command(CMD_GET_INFO)
}

/// The SET_LEDS reports for the first `count` LEDs: one per group of 4. Send them at least [`MIN_WRITE_GAP_MS`] apart.
/// LEDs the pad does not have are ignored by it, so `count` may be larger than the pad's.
pub fn set_leds(leds: &Leds, count: usize) -> Vec<[u8; REPORT_LEN]> {
    (0..count.min(MAX_KEYS))
        .step_by(LEDS_PER_REPORT)
        .map(|first| {
            let mut report = command(CMD_SET_LEDS);
            report[2] = first as u8;
            for (i, c) in leds.rgb[first..].iter().take(LEDS_PER_REPORT).flatten().enumerate() {
                report[3 + i] = *c;
            }
            report[15] = leds.effect as u8;
            report
        })
        .collect()
}

pub fn release() -> [u8; REPORT_LEN] {
    command(CMD_RELEASE)
}

/// Parses an IN report as returned by hidapi (report ID first).
pub fn parse(report: &[u8]) -> Option<Incoming> {
    if report.len() < 5 || report[0] != REPORT_ID {
        return None;
    }
    match report[1] {
        EVT_INFO => {
            let (keys, leds) = (report[2], report[3]);
            (1..=MAX_KEYS as u8).contains(&keys).then_some(Incoming::Info(Info { keys, leds }))
        }
        EVT_EVENT if report.len() >= 6 => parse_event(report).map(Incoming::Event),
        _ => None,
    }
}

fn parse_event(report: &[u8]) -> Option<Event> {
    let (control, value, held, seq) = (report[2], report[3], report[4], report[5]);
    let button = match control {
        k if (k as usize) < MAX_KEYS => Button::Key(k),
        CTRL_ENC_BTN => Button::Encoder,
        CTRL_ENC_ROT => return Some(Event { input: Input::Rotate { delta: value as i8 }, held, seq }),
        _ => return None,
    };
    let input = match value {
        1 => Input::Press { button },
        0 => Input::Release { button },
        _ => return None,
    };
    Some(Event { input, held, seq })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(control: u8, value: u8, held: u8, seq: u8) -> Vec<u8> {
        let mut r = vec![0; REPORT_LEN];
        r[..6].copy_from_slice(&[REPORT_ID, EVT_EVENT, control, value, held, seq]);
        r
    }

    fn ev(r: &[u8]) -> Event {
        match parse(r) {
            Some(Incoming::Event(e)) => e,
            other => panic!("expected an event, got {other:?}"),
        }
    }

    #[test]
    fn set_leds_layout() {
        let mut leds = Leds::solid([0, 0, 0]);
        leds.rgb = [[1, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12], [13, 14, 15], [16, 17, 18]];
        leds.effect = Effect::Pulse;
        let r = set_leds(&leds, 6);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0], [3, 2, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 2]);
        // the second group starts at LED 4 and the missing LEDs 6 and 7 are zero
        assert_eq!(r[1], [3, 2, 4, 13, 14, 15, 16, 17, 18, 0, 0, 0, 0, 0, 0, 2]);
    }

    #[test]
    fn three_leds_take_one_report() {
        let r = set_leds(&Leds::solid([9, 8, 7]), 3);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0], [3, 2, 0, 9, 8, 7, 9, 8, 7, 9, 8, 7, 9, 8, 7, 0]);
        assert_eq!(set_leds(&Leds::solid([1, 1, 1]), 0).len(), 0);
        assert_eq!(set_leds(&Leds::solid([1, 1, 1]), 99).len(), 2); // capped at MAX_KEYS
    }

    #[test]
    fn commands() {
        assert_eq!(heartbeat()[..2], [3, 1]);
        assert_eq!(release()[..2], [3, 3]);
        assert_eq!(get_info()[..2], [3, 4]);
        assert!(heartbeat()[2..].iter().all(|b| *b == 0));
    }

    #[test]
    fn parses_keys() {
        let e = ev(&event(1, 1, 0b0010, 7));
        assert_eq!(e, Event { input: Input::Press { button: Button::Key(1) }, held: 0b0010, seq: 7 });
        assert_eq!(ev(&event(5, 0, 0, 1)).input, Input::Release { button: Button::Key(5) });
    }

    #[test]
    fn parses_encoder() {
        assert_eq!(ev(&event(0x10, 0, 0, 8)).input, Input::Release { button: Button::Encoder });
        assert_eq!(ev(&event(0x11, 1, 0, 0)).input, Input::Rotate { delta: 1 });
        assert_eq!(ev(&event(0x11, 0xFF, 0x80, 0)).input, Input::Rotate { delta: -1 });
        assert_eq!(ev(&event(0x11, 0xFF, 0x80, 0)).held, 0x80);
    }

    #[test]
    fn parses_info() {
        let mut r = vec![0; REPORT_LEN];
        r[..5].copy_from_slice(&[REPORT_ID, EVT_INFO, 6, 6, 1]);
        assert_eq!(parse(&r), Some(Incoming::Info(Info { keys: 6, leds: 6 })));
        r[2] = 0;
        assert_eq!(parse(&r), None);
        r[2] = 7;
        assert_eq!(parse(&r), None);
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(parse(&[3, 1, 0]), None);
        assert_eq!(parse(&event(9, 1, 0, 0)), None); // not a key, not an encoder control
        assert_eq!(parse(&event(0, 2, 0, 0)), None);
        let mut wrong_id = event(0, 1, 0, 0);
        wrong_id[0] = 1;
        assert_eq!(parse(&wrong_id), None);
    }
}
