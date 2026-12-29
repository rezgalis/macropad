# macropad

Firmware and a Windows tray app for the cheap CH552G USB macropads (1–6 keys, a rotary encoder with push, one RGB LED
per key). The app picks a profile for the app you are using, colours the pad's LEDs to show which profile is active,
and runs that profile's actions: key chords, text, media keys, mouse, launching programs. When the app isn't running,
the pad works on its own as a normal keyboard with built-in profiles.

<!-- Screenshot: docs/screenshot.png (the app's Profiles tab) -->

```
 ┌──────────── pad (CH552G) ────────────┐        USB HID         ┌────────── Windows app (Tauri) ──────────┐
 │ 1–6 keys, encoder, push, LED per key │ ── events (0xFF00) ──▶ │ foreground app ─▶ profile resolver      │
 │ keyboard + mouse HID (fallback)      │ ◀── LED / heartbeat ── │ manual override ─▶ action runner        │
 └──────────────────────────────────────┘                        └─────────────────────────────────────────┘
```

## Features

- Profiles chosen per app by exe name, window title (regex), time of day and weekday, with a default profile.
- Switch profile by hand from the tray, or on the pad by holding the encoder and turning it (the LEDs preview each
  profile's colour). How long a manual choice lasts is a setting.
- Actions: chords, push-to-talk holds, text, media keys, clicks, scrolling, run a program, open a URL or file, shell
  commands, switch profile.
- An editor for profiles, rules and settings, with a diagram of the pad and live LED colour preview.
- Without the app (or on another computer), the pad falls back to its built-in profiles: copy/paste, Photoshop, game and
  auto-type.

## Hardware

AliExpress "CH552G mini keyboard" pads with 3 keys and an encoder, and 6-key pads like the
[padkit](https://github.com/denniswjpg/padkit) reference board. Other layouts with up to 6 keys need their pins set in
[board.h](firmware/ch552g_mini_keyboard/board.h).

## Platforms

| | Windows 10/11 | macOS, Linux |
|---|---|---|
| Pad, without the app | ✓ | ✓ (plain USB keyboard) |
| Tray app | ✓ | not yet: input injection and window tracking are Win32 only |
| Web flasher | ✓ (WinUSB driver needed once) | ✓ |

## Getting started

1. **Flash the pad.** Download the firmware for your pad (`…-3key.hex` or `…-6key.hex`) from
   [Releases](https://github.com/rezgalis/macropad/releases) and flash it with the
   [web flasher](https://rezgalis.github.io/macropad/), or build it yourself. The
   [firmware README](firmware/ch552g_mini_keyboard/README.md) explains both, and how to get a pad into bootloader mode.
2. **Install the app.** Run `Macropad_<version>_x64-setup.exe` from the same release. It installs for the current user
   (no admin rights) and starts with Windows. The installer is not code-signed, so Windows SmartScreen warns about it:
   choose *More info → Run anyway*.
3. **Plug in the pad.** The tray icon shows it as connected and the LEDs take the active profile's colour. Left-click
   the tray icon to open the editor. The [app README](app/README.md) documents the config format and every action.

## Repository

- [firmware/ch552g_mini_keyboard](firmware/ch552g_mini_keyboard): pad firmware (CH55xDuino / SDCC)
- [app](app): the Windows tray app (Tauri v2: Rust backend, Svelte 5 UI)
- [web](web): the WebUSB firmware flasher, published to GitHub Pages
- [docs/protocol.md](docs/protocol.md): the pad ↔ app wire format
- [docs/roadmap.md](docs/roadmap.md): design decisions, open work, known limitations
- [tools/hid_probe.py](tools/hid_probe.py): talk to the pad's host link without the app

## Development

Build steps are in each folder's README. Pull requests run the app's checks and build the firmware
([.github/workflows/ci.yml](.github/workflows/ci.yml)). Start the PR title with a type such as `feat:` or `fix:`: it
sets the next version number and goes in the changelog. [AGENTS.md](AGENTS.md) has the project rules: how the
protocol is versioned, the firmware's memory budget, and the release steps. It is written for coding agents and is just
as useful for people.

## Credits

The firmware is based on [eccherda/ch552g_mini_keyboard](https://github.com/eccherda/ch552g_mini_keyboard), which
provided the original reverse-engineering, pinout and Arduino port for this macropad. The USB stack comes from
[CH55xDuino](https://github.com/DeqingSun/ch55xduino) by Deqing Sun. The web flasher's bootloader protocol is ported
from [ch55xtool](https://github.com/MarsTechHAN/ch552tool).

## Licensing

The firmware is CC BY-SA 3.0 (inherited from upstream). The web flasher's protocol module is GPL-3.0, and everything
else is GPL-3.0-or-later. See [LICENSES.md](LICENSES.md).
