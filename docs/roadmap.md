# Roadmap & design decisions

## Decisions
- The pad stays a simple device: in host mode it reports raw events and shows colours. **All mapping logic lives in the app.**
- Fallback: with no host heartbeat for about 3 s, the pad runs its built-in profiles (`configuration.cpp`), so it works without the app.
- App stack: **Tauri v2** (Rust backend and web UI). Windows first. UI: Svelte 5 + TypeScript, built by Vite.
- Manual profile switch: tray menu or app window, **and** on the device by holding the encoder and rotating (the LEDs preview, release commits).
- Override expiry is a **user setting**: *until the foreground app changes* / *pinned until released* / *timeout N min*.
- Each profile has an LED colour, which shows the user which profile is active.
- One firmware source for every pad: `board.h` sets the key count and pins; the app asks the pad how many keys it has.
- Releases come from GitHub Actions: commit titles set the version (release-please), its tag builds the installer
  and every firmware variant; the web flasher on GitHub Pages serves the same firmware.

## Done
- Firmware host link: a vendor HID collection (usage page `0xFF00`, report ID 3) next to the keyboard and mouse,
  heartbeat timeout, host LED overlay ([protocol.md](protocol.md)). `tools/hid_probe.py` exercises it without the app.
- App: HID thread with keep-alive and reconnect, tray, foreground tracking, rule resolver, `SendInput` actions,
  encoder gestures, override policies, config hot reload, config editor with pad diagram and live colour preview.
- Packaging: per-user NSIS installer, start with Windows (default on, installed app only), single instance.
- 1–6 key pads (protocol 2.1: keys by index, `GET_INFO`, LEDs in groups of 4). Flash: 11,196 B (3 keys) and 11,409 B
  (6 keys) of 14,336 B; xRAM 347 / 374 of 876 B.
- Public release: CI, release and Pages workflows; WebUSB flasher.

## Next
- [ ] Six-key pad: check the app against the 6-key pad and fallback mode (keys 4–6 bindings, rainbow). Host mode was
  checked with `hid_probe.py` (6 keys, 6 LEDs, no gaps in `seq`). LED chain order may differ from key order on some clones.
- [ ] Web flasher: confirm on hardware (Windows with WinUSB, and macOS), then drop "experimental" from the page.
- [ ] Teams "mic in use" detection (`CapabilityAccessManager\ConsentStore\microphone`).
- [ ] macOS port of the app. The Win32 parts are:
  - `actions.rs`: `SendInput` keys, text and mouse; the key-name table is Windows virtual-key codes; `ShellExecuteW`,
    `cmd /C`, `%VAR%` expansion. On macOS: `CGEvent` (needs the Accessibility permission), `open`, `sh -c`, `cmd` as a
    modifier name.
  - `foreground.rs`: WinEvent hook and window enumeration. On macOS: `NSWorkspace` activation notifications for the app
    (bundle name or ID as the rule's `exe`); window titles need the Screen Recording permission.
  - `config.rs` (`%APPDATA%` path), `tray.rs` (Notepad for "Edit config file"), `default_config.json` (Ctrl chords).
  - Then drop the `compile_error!` in `lib.rs` (the `windows` crate is already Windows-only in `Cargo.toml`), and add a macOS job
    (`dmg` bundle) to `release.yml`. hidapi, the tray, autostart and single-instance plugins already work on macOS.

## Acceptance checks
- With the app closed, the pad behaves exactly like the standalone firmware.
- The probe script sees press, release and encoder events, and LED commands change the colours.
- Focus moves Teams → VS Code → browser, and the profile and LEDs follow.
- Hold + rotate previews profiles and release commits.
- Each override policy behaves as specified.
- Unplugging and replugging recovers within about 2 s; killing the app makes the pad fall back within about 3 s.

## Known limitations
- Windows (UIPI) blocks injected input to elevated windows unless the app is elevated too.
- Some anti-cheat games ignore injected input.
- The app drives one pad. All pads share one USB ID (`1209:C55D`, inherited from upstream) and the app opens the first
  it finds, so with a 3-key and a 6-key pad plugged in at once, which one it uses is not defined.
