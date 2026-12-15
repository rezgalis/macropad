// SPDX-License-Identifier: GPL-3.0-or-later
//! Pad connection: finds the host-link HID collection, keeps the pad in host mode and reconnects after unplugging.
//! Runs on its own thread. See docs/protocol.md.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};
use serde::Serialize;

use crate::protocol::{self, Event, Incoming, Leds};

/// The pad falls back after 3 s without a keep-alive.
const KEEPALIVE_EVERY: Duration = Duration::from_secs(1);
const RETRY_EVERY: Duration = Duration::from_millis(500);
/// Also bounds how long a command waits before it is written.
const READ_TIMEOUT_MS: i32 = 20;
const WRITE_GAP: Duration = Duration::from_millis(protocol::MIN_WRITE_GAP_MS);

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PadEvent {
    Connected { firmware: String },
    /// The pad's key and LED count, shortly after it connected.
    Info { keys: u8, leds: u8 },
    /// A pad is plugged in but its firmware predates this app's protocol.
    Outdated { firmware: String },
    Disconnected,
    Input(Event),
}

enum Command {
    SetLeds(Leds),
    Shutdown,
}

enum End {
    Lost,
    Shutdown,
}

/// Handle to the pad thread. Dropping it sends RELEASE, so the pad falls back at once.
pub struct Device {
    tx: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl Device {
    pub fn start(leds: Leds, on_event: impl Fn(PadEvent) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("pad".into())
            .spawn(move || run(rx, leds, on_event))
            .expect("spawn pad thread");
        Self { tx, thread: Some(thread) }
    }

    pub fn set_leds(&self, leds: Leds) {
        let _ = self.tx.send(Command::SetLeds(leds));
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(rx: Receiver<Command>, mut leds: Leds, on_event: impl Fn(PadEvent)) {
    let mut api = match HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            eprintln!("pad: hidapi init failed: {e}");
            return;
        }
    };
    let mut warned_outdated = false;
    loop {
        match open(&mut api) {
            Some(found) if found.bcd >= protocol::MIN_FIRMWARE => {
                warned_outdated = false;
                on_event(PadEvent::Connected { firmware: found.firmware });
                if let End::Shutdown = session(&found.dev, &rx, &mut leds, &on_event) {
                    return;
                }
                on_event(PadEvent::Disconnected);
            }
            Some(found) => {
                if !std::mem::replace(&mut warned_outdated, true) {
                    on_event(PadEvent::Outdated { firmware: found.firmware });
                }
            }
            None => warned_outdated = false,
        }
        match rx.recv_timeout(RETRY_EVERY) {
            Ok(Command::SetLeds(l)) => leds = l,
            Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

struct Found {
    dev: HidDevice,
    /// From bcdDevice, e.g. "2.1.0".
    firmware: String,
    bcd: u16,
}

/// Opens the vendor collection.
fn open(api: &mut HidApi) -> Option<Found> {
    api.refresh_devices().ok()?;
    let info = api.device_list().find(|d| {
        d.vendor_id() == protocol::VID && d.product_id() == protocol::PID && d.usage_page() == protocol::USAGE_PAGE
    })?;
    let bcd = info.release_number();
    let firmware = format!("{}.{}.{}", bcd >> 8, (bcd >> 4) & 0xF, bcd & 0xF);
    let dev = info.open_device(api).ok()?;
    Some(Found { dev, firmware, bcd })
}

/// Writes to the pad, keeping its minimum gap between OUT reports: it holds one pending report at a time.
struct Link<'a> {
    dev: &'a HidDevice,
    last_write: Instant,
}

impl Link<'_> {
    fn write(&mut self, report: &[u8]) -> bool {
        if let Some(wait) = WRITE_GAP.checked_sub(self.last_write.elapsed()) {
            thread::sleep(wait);
        }
        self.last_write = Instant::now();
        self.dev.write(report).is_ok()
    }

    fn write_leds(&mut self, leds: &Leds, count: usize) -> bool {
        protocol::set_leds(leds, count).iter().all(|r| self.write(r))
    }
}

fn session(dev: &HidDevice, rx: &Receiver<Command>, leds: &mut Leds, on_event: &impl Fn(PadEvent)) -> End {
    let mut link = Link { dev, last_write: Instant::now().checked_sub(WRITE_GAP).unwrap_or_else(Instant::now) };
    // LEDs the pad has, once it told us. Until then every group goes out: the pad ignores LEDs it does not have.
    let mut pad_leds: Option<usize> = None;

    // SET_LEDS doubles as the keep-alive: if the pad fell back in between (host stalled > 3 s), the next one
    // restores the colours, which a bare HEARTBEAT would not.
    if !link.write(&protocol::get_info()) || !link.write_leds(leds, protocol::MAX_KEYS) {
        return End::Lost;
    }
    let mut last_sent = Instant::now();
    let mut buf = [0u8; protocol::REPORT_LEN];
    loop {
        loop {
            match rx.try_recv() {
                Ok(Command::SetLeds(l)) => {
                    *leds = l;
                    if !link.write_leds(leds, pad_leds.unwrap_or(protocol::MAX_KEYS)) {
                        return End::Lost;
                    }
                    last_sent = Instant::now();
                }
                Ok(Command::Shutdown) | Err(TryRecvError::Disconnected) => {
                    link.write(&protocol::release());
                    return End::Shutdown;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        match dev.read_timeout(&mut buf, READ_TIMEOUT_MS) {
            Ok(0) => {}
            Ok(n) => match protocol::parse(&buf[..n]) {
                Some(Incoming::Event(event)) => on_event(PadEvent::Input(event)),
                Some(Incoming::Info(info)) => {
                    pad_leds = Some(info.leds as usize);
                    on_event(PadEvent::Info { keys: info.keys, leds: info.leds });
                }
                None => {}
            },
            Err(_) => return End::Lost,
        }
        if last_sent.elapsed() >= KEEPALIVE_EVERY {
            // Ask again until the pad answers: a reply can be lost behind another report.
            let asked = pad_leds.is_some() || link.write(&protocol::get_info());
            if !asked || !link.write_leds(leds, pad_leds.unwrap_or(protocol::MAX_KEYS)) {
                return End::Lost;
            }
            last_sent = Instant::now();
        }
    }
}
