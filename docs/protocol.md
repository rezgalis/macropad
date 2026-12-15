# Host link protocol

This file is the single source of truth for the pad ↔ app wire format. Change it first, then change the firmware and
the app in the same commit.

## Device
- USB VID `0x1209`, PID `0xC55D`. `bcdDevice` 2.1.0 or newer means the firmware speaks this protocol. Firmware 2.0.x
  speaks an older three-key layout that the app no longer understands: reflash it.
- One HID interface carries three top-level collections. Windows exposes each one as its own HID device path:

| Report ID | Collection | Direction | Used by |
|---|---|---|---|
| 1 | Generic Desktop / Keyboard | IN 8 B, OUT 1 B (LEDs) | fallback mode |
| 2 | Generic Desktop / Mouse | IN 4 B | fallback mode |
| 3 | **Vendor: usage page `0xFF00`, usage `0x01`** | IN 15 B, OUT 15 B | host link |

- The app opens the collection whose usage page is `0xFF00`. Windows keeps the keyboard and mouse collections to
  itself, but the vendor collection can be opened without admin rights.
- Every report 3 is 16 bytes on the wire: the report ID `0x03`, then a 15-byte payload. Bytes not described below are
  reserved, so send them as 0 and ignore them on receipt. With hidapi, write a 16-byte buffer that starts with `0x03`.
  `hid_read` returns the same 16 bytes, starting with `0x03`.
- Both directions use the interrupt endpoints (EP1 IN and EP1 OUT, 16 B, 10 ms polling). Feature reports are not used.

## Modes
- **Fallback** (after power-up): the pad runs the built-in profiles from `configuration.cpp` as a plain keyboard and
  mouse, and sends nothing on report 3.
- **Host**: the pad enters host mode when it receives `HEARTBEAT` or `SET_LEDS`. In host mode it sends no keyboard or
  mouse reports of its own. It reports raw events on report 3 and shows the colours the host sends.
- The pad returns to fallback when no `HEARTBEAT` or `SET_LEDS` has arrived for **3000 ms**, or at once on `RELEASE`.
  The host sends `HEARTBEAT` about every **1000 ms**.
- A release is reported to the side that received the press. A button pressed in fallback mode and released in host
  mode completes in fallback mode, and the host never sees that release. A button pressed in host mode and released
  after fallback took over still sends its release event to the host.
- Bootloader entry works in both modes: hold the encoder at plug-in, or press the encoder and keys 1–3 together.

## Pad → host (IN, report 3)

The pad has `N` keys and `N` LEDs, fixed when the firmware is built (`NUM_KEYS` in `firmware/ch552g_mini_keyboard/board.h`,
at most 6). The host learns `N` with `GET_INFO`. Keys are numbered from 1, in the pad's own order.

Byte 0 is the report type.

### `0x01` EVENT

| Byte | Field | Values |
|---|---|---|
| 0 | type | `0x01` |
| 1 | control | `0`…`N-1` key 1…N, `0x10` encoder button, `0x11` encoder rotation |
| 2 | value | buttons: `1` press, `0` release. Rotation: signed int8, `+1` clockwise, `-1` (`0xFF`) counter-clockwise |
| 3 | held | buttons held in host mode, after this event: bit 0…6 key 1…7, bit 7 encoder button |
| 4 | seq | increments by 1 with each event (wraps at 255). A gap means the host missed events. |

Each rotation detent is one event. The pad sends no auto-repeat; hold detection is up to the host.

### `0x02` INFO
The reply to `GET_INFO`.

| Byte | Field | Values |
|---|---|---|
| 0 | type | `0x02` |
| 1 | keys | number of keys `N` |
| 2 | leds | number of LEDs (one per key, in key order, so the same as `N`) |
| 3 | revision | protocol revision, `1` for this layout |

## Host → pad (OUT, report 3)

| Byte | Field | Values |
|---|---|---|
| 0 | command | see below |
| 1… | arguments | depend on the command |

### `0x01` HEARTBEAT
No arguments. Enters or keeps host mode.

### `0x02` SET_LEDS
Enters or keeps host mode, like `HEARTBEAT`. One report sets up to 4 LEDs, so a 6-LED pad takes two reports.

| Byte | Field |
|---|---|
| 1 | first LED: index of the first LED in this report (0 = key 1) |
| 2–4 | LED `first` R, G, B |
| 5–7 | LED `first+1` R, G, B |
| 8–10 | LED `first+2` R, G, B |
| 11–13 | LED `first+3` R, G, B |
| 14 | effect: `0` solid, `1` blink (about 1 s period), `2` pulse (about 2 s period) |

- LEDs past the pad's last LED are ignored, so a host that does not know `N` can always send full groups of 4. The effect
  applies to every LED and is taken from each report: send the same value in all of them.
- The pad keeps one pending OUT report and handles it in its main loop (every ~5 ms), so leave at least 15 ms between two
  reports. The second half of a 6-LED update would otherwise overwrite the first.
- Values are raw 0–255 PWM. The LEDs are bright, so the host is responsible for dimming. Values up to about 40 suit a
  desk.
- Until the first `SET_LEDS` in a host session, the LEDs are off.
- While a key is held, the pad shows its LED as white. This is local feedback and the host does not control it.

### `0x03` RELEASE
No arguments. Returns to fallback mode at once. Send it when the app exits cleanly.

### `0x04` GET_INFO
No arguments. The pad answers with an `INFO` report. It does not enter host mode and does not count as a heartbeat.

Unknown commands are ignored and do not count as a heartbeat.
