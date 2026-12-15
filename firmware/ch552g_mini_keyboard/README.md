# CH552G macropad firmware

Arduino firmware for CH552G mini keyboards with 1-6 keys and a rotary encoder. Based on
[eccherda/ch552g_mini_keyboard](https://github.com/eccherda/ch552g_mini_keyboard) (CC BY-SA 3.0).

## Board setup

[board.h](board.h) is the one place to describe the pad: the number of keys, their pins, the encoder pins and what the
LEDs do when no app is connected. Everything else (key handling, LEDs, the host link, the fallback profiles) follows from it.

| Setting | Meaning |
|---|---|
| `NUM_KEYS` | keys on the pad, 1-6 (default 6). One LED per key, in key order. |
| `FALLBACK_RAINBOW` | `1` (default): LEDs run a slow rainbow while no app is connected. `0`: they stay dark. Key-press, menu and auto-mode colours show either way. |
| `KEY_PIN_n`, `ENCODER_*_PIN` | wiring, Arduino numbering (`11` = P1.1) |

Both settings can also be given when building, without editing the file (see below).

Wiring of the two pads this has run on:

| Function | 3-key pad | 6-key pad ([padkit](https://github.com/denniswjpg/padkit) reference board) |
|---|---|---|
| Keys 1, 2, 3 | P1.1, P1.7, P1.6 | P1.1, P1.7, P1.6 |
| Keys 4, 5, 6 | - | P1.5, P1.4, P3.2 |
| Encoder push | P3.3 | P3.3 |
| Encoder A / B | P3.1 / P3.0 | P3.1 / P3.0 |
| WS2812 LEDs | P3.4 | P3.4 |

The pin map of a 6-key clone can differ. If keys come out wrong, padkit's `firmware/scanner` types a letter per pin
you pull low, which shows the real wiring. Then change the `KEY_PIN_n` lines.

The fallback profiles in [configuration.cpp](configuration.cpp) bind keys 4-6 only in the first profile (copy/paste).
Keys without a binding do nothing in fallback mode.

## Flash a release build

Each [release](https://github.com/rezgalis/macropad/releases) has the firmware for 3-key and 6-key pads, with and
without the rainbow (`-dark`). Two ways to flash it:

- **In the browser:** [rezgalis.github.io/macropad](https://rezgalis.github.io/macropad/) (Chrome or Edge, WebUSB). On
  Windows it needs the WinUSB driver on the bootloader once; the page explains how.
- **With the Arduino toolchain** (requirements below): `.\build.ps1 -Hex macropad-fw-<version>-6key.hex`.

Either way, put the pad in bootloader mode first (see [Entering the bootloader](#entering-the-bootloader)).

## Build & flash (Windows)

Requirements:
- Arduino IDE 2.x (or `arduino-cli` on PATH), with the board package **CH55xDuino** from
  `https://raw.githubusercontent.com/DeqingSun/ch55xduino/ch55xduino/package_ch55xduino_mcs51_index.json`
- The bootloader device (USB `4348:55E0`) needs WCH's CH375 driver.

```powershell
.\build.ps1                      # compile with the settings in board.h
.\build.ps1 -Keys 3              # 3-key pad
.\build.ps1 -Keys 6 -Rainbow 0   # 6 keys, dark LEDs without the app
.\build.ps1 -Upload              # compile, wait for the bootloader, upload
.\build.ps1 -Hex <file>.hex      # upload a release build without compiling
```

Build the right `-Keys` for the pad: the app asks the pad how many keys it has, so a wrong count shows the wrong keys.

`build.ps1` uses the arduino-cli bundled with Arduino IDE (else the one on PATH) and this FQBN:
`CH55xDuino:mcs51:ch552:usb_settings=user148,clock=16internal,bootloader_pin=p36,upload_method=usb`.
In the IDE that means: board CH552, USB setting "USER CODE w/148B USB RAM", clock "16 MHz internal", bootloader pin P3.6.

On Linux or macOS, [ci-build.sh](ci-build.sh) builds every variant with `arduino-cli` (it is what the GitHub
workflows run): `./ci-build.sh dev out`.

Gotchas:
- **sdcc.sh patch:** CH55xDuino's `MCS51Tools\<ver>\wrapper\sdcc.sh` uses bash arrays, which break under Windows
  `busybox ash`, so every compile fails. `build.ps1` runs [tools/patch-sdcc.ps1](tools/patch-sdcc.ps1) first, which
  fixes the installed copy (keeping `sdcc.sh.orig`) and leaves a fixed one alone. Updating the core brings the bug back
  until the next build. Building from the Arduino IDE needs the same fix: run the script once.
- **Smart App Control** blocks `sdar.exe`. It has to be turned off.
- **Upload window:** the bootloader only listens for about 2 s. `build.ps1 -Upload` waits for the device to appear before uploading.
- `Multiple definition of _dummy_variable` linker warnings are harmless.
- **`-Keys` / `-Rainbow` define flags** go in `compiler.c.extra_flags` and `compiler.cpp.extra_flags`. Do not use
  `build.extra_flags`: the board option already sets it (the USB RAM setting), and replacing it fails with
  "Require USB RAM".
- **Flash the right key count per pad.** The 3-key and 6-key pads run the same code built with a different `-Keys`.
  The app asks the pad how many keys it has, so a wrong build shows the wrong layout.

## Entering the bootloader

- Hold the **encoder button** while plugging in USB, or
- press the **encoder and keys 1-3** together while running, or
- **3-key pad, never flashed:** short **R12** on the underside (pulls P3.6 up) while plugging in.
- **6-key pad, never flashed (or if the firmware hangs):** the ROM bootloader starts when **P1.5 is low at power-up**. On
  the reference board that is the empty **SW2** footprint on the back, next to the chip: bridge its two pads with
  tweezers while plugging in. P1.5 is also key 4, so holding key 4 at plug-in may do the same without opening the case.
  Nothing needs soldering.

Windows: the bootloader (USB `4348:55E0`) must be bound to WCH's `ch375wdm` driver, class "WCH". If Device Manager shows
"USB Module (COMx)" with Code 10, an old libwdi/usbser driver has taken it: remove that driver package with
`pnputil /delete-driver oemNN.inf /uninstall /force` (admin) and plug the pad in again. Start `build.ps1 -Upload` first,
then plug in: if the pad has been sitting in the bootloader for minutes, the upload says "No CH55x USB Found".

## Behaviour (host mode)

While the app sends heartbeats, the pad reports raw button and encoder events on a vendor HID collection and shows the
app's LED colours. It sends no keystrokes of its own. See [docs/protocol.md](../../docs/protocol.md). To test without the
app, run `python tools/hid_probe.py` (needs `pip install hidapi`).

## Behaviour (standalone / fallback)

With no heartbeat for about 3 s, the pad runs on its own. Hold the encoder and rotate to choose between the built-in profiles in [configuration.cpp](configuration.cpp)
(copy/paste, Photoshop, game, auto-type). The LEDs show the selection.
