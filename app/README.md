# macropad app

Windows tray app (Tauri v2) that drives the pad over the host link in [docs/protocol.md](../docs/protocol.md).
It picks a profile for the foreground window, colours the pad's LEDs with it, and runs the profile's actions.
Rust backend in `src-tauri/`; the window (status and config editor) is Svelte 5 + TypeScript in `src/`, built by Vite.

| Module | Role |
|---|---|
| `src-tauri/src/protocol.rs` | encode/decode report 3 |
| `src-tauri/src/device.rs` | HID thread: finds the vendor collection, 1 s keep-alive, reconnects, sends RELEASE on exit |
| `src-tauri/src/foreground.rs` | WinEvent hook thread: foreground exe and title |
| `src-tauri/src/config.rs` | loads and validates the config below |
| `src-tauri/src/resolver.rs` | rules → profile |
| `src-tauri/src/actions.rs` | `SendInput` keys/text/mouse, run/open/shell |
| `src-tauri/src/gestures.rs` | encoder hold-and-turn profile switching (pure state) |
| `src-tauri/src/engine.rs` | thread that ties it together: profile choice, overrides, LEDs, actions, config hot reload |
| `src-tauri/src/tray.rs` | tray icon: pad and profile status, profile switch menu, Open, Edit config, Quit |
| `src-tauri/src/lib.rs` | app wiring, the commands the window calls, single instance, start with Windows |
| `src-tauri/windows/hooks.nsh` | installer hook: uninstall removes the startup entry |
| `src/lib/config.ts` | config file ↔ editable form (unit-tested; the backend validates on save) |
| `src/lib/*Tab.svelte` | Status, Profiles (pad diagram), Rules, Settings |

## Run

Requirements: Rust (`winget install Rustlang.Rustup`), Visual Studio Build Tools with the C++ workload, WebView2, Node.

```powershell
cd app
npm install
npm run dev                         # tray app; left-click the tray icon to open the window
npm run check; npm test             # type-check and test the UI
cd src-tauri; cargo test            # backend tests
```

## Install

Download the setup from [Releases](https://github.com/rezgalis/macropad/releases), or build it:

```powershell
cd app
npm run build    # -> src-tauri\target\release\bundle\nsis\Macropad_<version>_x64-setup.exe
```

Run the setup. It installs for the current user (no admin) into `%LOCALAPPDATA%\Macropad`, adds a Start-menu entry,
and appears in Settings → Apps for uninstalling. Running a newer setup upgrades in place and keeps your settings.
For each new installer, raise `version` in `src-tauri/tauri.conf.json` first (keep `Cargo.toml` and `package.json` in
step), so the setup is recognised as an upgrade. Releases are built by GitHub Actions from a version tag; see
AGENTS.md → Releases.

- **Start with Windows** is on after the first run of the installed app; switch it in Settings or in Task Manager →
  Startup apps (same switch). Dev builds never register themselves.
- Only one copy runs: starting Macropad again opens the window of the running one. That includes `npm run dev`, so
  quit the installed app from the tray before developing.
- Uninstalling removes the startup entry. Your config in `%APPDATA%\macropad` stays.
- The installer is unsigned. Locally built, it runs without a SmartScreen prompt; downloaded or copied to another PC
  it shows "Windows protected your PC" (More info → Run anyway), and Smart App Control blocks it.

## Using it

- The pad's LEDs show the active profile's colour. The tray tooltip and the window's Status tab say which profile is
  active and why (which rule matched, the default, or a manual choice).
- **Switch profile by hand**: hold the encoder and turn it; the LEDs blink in the colour of the profile you would get,
  in the order of the Profiles list. Release to switch. Landing on the profile the rules would pick anyway returns to
  automatic. The tray menu (Switch profile) and the Status tab do the same, and so do `profile` / `auto` actions.
- How long a manual choice lasts is a setting: until you switch to another app (default), until you switch back to
  automatic, or for N minutes.
- An encoder click without turning runs the profile's encoder-press actions (on release).
- Edit profiles, rules and settings in the window, then Save (or Ctrl+S). Colour and brightness changes preview on the
  pad while you drag.

Gotchas:
- **Smart App Control** blocks every locally built unsigned executable, including cargo build scripts
  (`An Application Control policy has blocked this file. (os error 4551)`). It has to be off for Rust builds.
- Pad firmware older than 2.1.0 (the three-key protocol) is refused: the tray says "firmware … is too old". Reflash it,
  see `firmware/ch552g_mini_keyboard/README.md`.
- Close the window to hide it. Quit from the tray menu: that sends RELEASE so the pad falls back at once.
- Windows blocks injected input to windows running as administrator unless the app runs elevated too. The activity
  log shows "input was blocked" when that happens.

## Config

`%APPDATA%\macropad\config.json`, created with a starter config on first run. `run`, `open` and `shell` actions
start whatever the config names, with your rights, so only use config files you wrote or trust. The window edits it; you can also
edit it by hand (tray: Edit config file). Changes apply on save. If the file has an error, the app keeps the last good
config and shows the error in the window.

An excerpt (the rules name profiles that are left out here):

```json
{
  "brightness": 15,
  "override": { "until": "app_change" },
  "default_profile": "Default",
  "profiles": [
    {
      "name": "VS Code",
      "colour": "#0078d4",
      "effect": "solid",
      "controls": {
        "button1": { "keys": "ctrl+c" },
        "button2": [{ "keys": "ctrl+k" }, { "keys": "ctrl+c" }],
        "button3": { "hold": "ctrl+space" },
        "encoder_press": "auto",
        "encoder_cw": { "scroll": -2 },
        "encoder_ccw": { "scroll": 2 }
      }
    }
  ],
  "rules": [
    { "profile": "VS Code", "exe": "Code.exe" },
    { "profile": "Teams", "exe": "ms-teams.exe", "title": "meeting|call" },
    { "profile": "Focus", "time": "09:00-12:00", "days": ["mon", "tue", "wed", "thu", "fri"] }
  ]
}
```

- `brightness`: percent (0–100) applied to profile colours. The LEDs are bright, so 10–20 suits a desk.
- `override`: how long a manual profile choice lasts: `{ "until": "app_change" }` (default), `{ "until": "pinned" }`,
  or `{ "until": "timeout", "minutes": 30 }`.
- `colour`: `#rrggbb`. `effect`: `solid` (default), `blink` or `pulse`.
- `controls`: `button1`–`button6` (the pad's key order), `encoder_press`, `encoder_cw`, `encoder_ccw`. Each takes one
  action or a list run in order. Missing controls do nothing. A pad with fewer keys ignores the higher buttons, and the
  Profiles tab shows as many keys as the connected pad reports. `encoder_press` runs on a click (release without
  turning), so a `hold` there taps.
- `rules` are checked in order; the first match picks the profile, otherwise `default_profile` applies. All conditions
  in a rule must match, and a missing condition matches anything:
  - `exe`: a name or list of names; case-insensitive, `.exe` optional.
  - `title`: a [regex](https://docs.rs/regex/latest/regex/#syntax), case-insensitive, matched anywhere in the title.
  - `time`: `HH:MM-HH:MM`, local time; may cross midnight (`22:00-06:00`).
  - `days`: `mon` … `sun`; compared with today's day.

### Actions

| Action | Effect |
|---|---|
| `{ "keys": "ctrl+shift+p" }` | tap a chord |
| `{ "hold": "ctrl+space" }` | hold a chord while the button is held (push-to-talk); taps on the encoder |
| `{ "text": "Kind regards,\n" }` | type text (any characters; `\n` is Enter, `\t` is Tab) |
| `{ "click": "left" }` | `left`, `right` or `middle` |
| `{ "scroll": 3 }` / `{ "hscroll": 3 }` | wheel notches; positive is up / right |
| `{ "run": ["notepad.exe", "notes.txt"] }` | start a program (a string or `[program, args…]`), in its own folder |
| `{ "open": "https://example.com" }` | open a URL, file, folder or registered app with its default handler |
| `{ "shell": "echo hi > %TEMP%\\x.txt" }` | run a `cmd /C` command line without a window |
| `{ "profile": "Teams" }` | switch profile manually; stays until `auto` |
| `"auto"` | back to automatic profile choice |
| `"none"` | do nothing |

`run` and `open` expand environment variables, e.g. `{ "run": "%LOCALAPPDATA%\\Programs\\App\\App.exe" }` (JSON needs
`\\` for each `\`). Store (MSIX) apps live in a protected folder and are started through the shell instead:
`{ "open": "shell:AppsFolder\\<AppID>" }`, where `Get-StartApps` in PowerShell lists each app's AppID (Claude Desktop:
`Claude_pzs8sxrjxfjjc!Claude`).

Key names for chords: modifiers `ctrl`, `shift`, `alt`, `win`; letters and digits; `f1`–`f24`; `enter`, `esc`, `tab`,
`space`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `up`, `down`, `left`, `right`,
`printscreen`, `pause`, `capslock`, `menu`, `num0`–`num9`; media `play_pause`, `next_track`, `prev_track`, `stop`,
`volume_up`, `volume_down`, `volume_mute`; any single punctuation character on your layout (`ctrl+/`), and `plus` for `+`.

To pick a side, use `lctrl`, `rctrl`, `lshift`, `rshift`, `lalt`, `ralt` (or `altgr`), `lwin`, `rwin`. The plain names act
as the left key. Record writes the plain name for left keys and `rctrl`, `rshift`, `ralt`, `rwin` for right ones.
