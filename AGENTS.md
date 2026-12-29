# macropad

A CH552G USB macropad (1–6 keys, rotary encoder with push, one RGB LED per key), driven by a Windows tray app. The app picks a profile per
foreground app and colours the pad's LEDs to show which profile is active.

## How it works
- **Host mode:** while the app sends heartbeats (about 1 s apart), the pad only reports raw events (button press/release,
  encoder ±1) on a vendor HID collection (usage page `0xFF00`, report ID 3). It shows the LED colours the app sends. The app
  resolves the profile and performs actions with `SendInput`.
- **Fallback mode:** with no heartbeat for about 3 s, the pad runs the built-in profiles in
  `firmware/ch552g_mini_keyboard/configuration.cpp` as a plain keyboard + mouse HID. Every firmware change keeps fallback working.
- **Profiles** belong to the app: chosen automatically by foreground exe/title and time rules, or overridden manually from the
  tray or by holding the encoder and rotating. When an override expires is a user setting.
- **Protocol:** `docs/protocol.md` is the single source of truth for the wire format. Update it first, then change firmware and
  app in the same commit. A wire-format change also bumps `ReleaseNumber` in
  `firmware/ch552g_mini_keyboard/src/userUsbHidKeyboardMouse/USBconstant.c` and `MIN_FIRMWARE` in
  `app/src-tauri/src/protocol.rs`, so the app refuses firmware it cannot read. Both must be flashed/installed together.
- **Roadmap:** read `docs/roadmap.md` before starting on one of its "Next" items. It holds the decisions, open work,
  acceptance checks and known limitations. Tick an item there when it is done.

## Firmware: `firmware/ch552g_mini_keyboard/`
- **Board:** `firmware/ch552g_mini_keyboard/board.h` holds the key count (`NUM_KEYS`), the pins and `FALLBACK_RAINBOW`;
  everything else follows from it. `build.ps1 -Keys n -Rainbow 0|1` overrides them for one build. The app asks the pad
  how many keys it has (`GET_INFO`), so build the right count for each pad.
- Compile with `powershell -NoProfile -ExecutionPolicy Bypass -File firmware\ch552g_mini_keyboard\build.ps1`. Under Windows
  PowerShell 5.1, piping it with `2>&1` turns harmless linker warnings (`Multiple definition of _dummy_variable`) into a
  failure.
- Flashing is a hand-off: the user puts the pad in bootloader mode, then runs `build.ps1 -Upload`. Bootloader entry is in
  the firmware README. Keep both entry paths in code (encoder held at plug-in; encoder and keys 1–3 pressed together). Without
  them, reflashing means opening the case. A never-flashed 6-key pad enters it through the empty SW2 pads on the back
  (P1.5 low at power-up), no soldering.
- If the toolchain fails (sdcc, sdar, upload), read the Gotchas in `firmware/ch552g_mini_keyboard/README.md`.
  `build.ps1` runs `tools/patch-sdcc.ps1`, which fixes CH55xDuino's `sdcc.sh` for Windows.
- `ci-build.sh` builds every variant with `arduino-cli` (Linux/macOS, and the GitHub workflows). Keep its FQBN and define
  flags in step with `build.ps1`.
- The toolchain is **SDCC**, which compiles C only. Write plain C in every firmware file, including `.cpp` and `.ino`.
- The folder name must equal the `.ino` name (Arduino rule).
- **Budget:** flash is 14,336 B and xRAM 876 B. The 3-key build is 11,196 B (78%) and 347 B xRAM; the 6-key build is
  11,409 B (79%) and 374 B xRAM. After each change, report the "Sketch uses / Global variables" lines from the build output.
  - The `configurations` table is small on purpose: inline key sequences are at most `SEQUENCE_MAX` (8) and mouse lists
    `MOUSE_EVENTS_MAX` (5) long (`src/keyboard.h`). Longer text goes in a `__code` array (`BUTTON_AUTO_KEYBOARD`).
- Memory placement: `__code` = flash, `__xdata` = xRAM, `__data` = scarce internal RAM. Large buffers and tables go in
  `__xdata`/`__code`.
- USB callbacks (`USB_EP1_OUT`, `USB_EP1_IN`, …) run in interrupt context: copy the data into a mailbox and handle it in `loop()`.

## App: `app/`
Tauri v2: Rust backend in `app/src-tauri/`, Svelte 5 + TypeScript UI in `app/src/` (Vite). Modules and the config
format are in `app/README.md`.
- Before handing back app changes, run `cargo clippy --all-targets -- -D warnings` and `cargo test` in `app/src-tauri/`,
  and `npm run check` and `npm test` in `app/`. All must be clean; CI runs the same. On a fresh clone, run
  `npm run vite:build` once first: the Rust build embeds `app/dist`.
- Windows only for now: `lib.rs` stops other targets with `compile_error!`. The Win32 parts and what replaces them on
  macOS are listed in `docs/roadmap.md` → "macOS port".
- The config format is defined twice: `config.rs` (validation) and `src/lib/config.ts` (the editor). Change both, plus
  the starter config `default_config.json` and `app/README.md`.
- **Installed copy:** only one Macropad runs at a time. If an installed one is running, ask the user to quit it from
  the tray before `npm run dev`; otherwise the dev run just opens the installed window and exits.
- **Packaging** (installer build, version bump, start with Windows, upgrade/uninstall behaviour): `app/README.md` →
  Install.
- A Rust build failing with `os error 4551` means Smart App Control is on. The user turns it off; see `app/README.md` →
  Gotchas.

## Web flasher: `web/`
Static page (no build step) that flashes the firmware over WebUSB, published to GitHub Pages by
`.github/workflows/pages.yml` together with freshly built firmware and `firmware/manifest.json`.
- `flasher.js`: CH552 bootloader protocol (ported from ch55xtool, so GPL-3.0-only). `ihex.js`: Intel HEX parser.
  `app.js`: the page.
- Test locally with `python -m http.server` in `web/` (WebUSB needs https or localhost). Copy `.hex` files and a
  `manifest.json` from `ci-build.sh` into `web/firmware/`, or use the page's file picker. Flashing needs a pad in
  bootloader mode, so it is a hand-off to the user.

## Releases
[release-please](https://github.com/googleapis/release-please) derives versions from commit titles on `main`, so every
commit there is a [Conventional Commit](https://www.conventionalcommits.org). PRs are squash-merged and the PR title
becomes that commit; `pr-title.yml` checks it. Commits pushed straight to `main` need the prefix too: release-please
skips a title without one.

| Title | Next version (from 0.4.0) |
|---|---|
| `fix: …` | 0.4.1 |
| `feat: …` | 0.5.0 |
| `feat!: …` (breaking) | 0.5.0; 1.0.0 only with a `Release-As: 1.0.0` line in the commit body |
| `docs:`, `chore:`, `ci:`, `refactor:`, `test:`, `build:`, `style:` | no release |

1. `release-please.yml` keeps a release PR open that raises the version everywhere (files in
   `release-please-config.json`) and writes `CHANGELOG.md`. Leave those, and `.release-please-manifest.json`, to it.
2. The user merges that PR. It creates the tag and a **draft** release, and `release.yml` attaches the NSIS installer
   and the four firmware variants.
3. The user reviews the draft on GitHub and publishes it. Publishing runs `pages.yml`, which updates the web flasher.

- `ReleaseNumber` and `MIN_FIRMWARE` follow the wire format, not the release version, and stay manual (see Protocol).
  A change to them is breaking (`feat!:`), since pad and app must be updated together.
- Pre-release: on a branch, set the version by hand, then tag and push `vX.Y.Z-rc1`; `release.yml` builds it.

## Conventions
- New files take their folder's licence: `firmware/` is CC BY-SA 3.0 (inherited from upstream), `web/flasher.js` is
  GPL-3.0-only, everything else is GPL-3.0-or-later. See `LICENSES.md`.
