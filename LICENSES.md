# Licensing

This repository contains parts under different licences.

| Path | Licence | Why |
|---|---|---|
| `firmware/` | [CC BY-SA 3.0](firmware/ch552g_mini_keyboard/LICENCE) | Derived from [eccherda/ch552g_mini_keyboard](https://github.com/eccherda/ch552g_mini_keyboard), which is CC BY-SA 3.0; share-alike requires keeping it. |
| `web/flasher.js` | [GPL-3.0](COPYING) (version 3 only) | The CH55x bootloader protocol is ported from [ch55xtool](https://github.com/MarsTechHAN/ch552tool), which is GPL-3.0. |
| everything else (`app/`, `web/`, `tools/`, `docs/`, root files) | [GPL-3.0-or-later](COPYING) | Copyleft licence suited to software. |

The USB stack under `firmware/ch552g_mini_keyboard/src/userUsbHidKeyboardMouse/` originates from
[CH55xDuino](https://github.com/DeqingSun/ch55xduino) examples by Deqing Sun.

`firmware/ch552g_mini_keyboard/tools/patch-sdcc.ps1` edits a file of the CH55xDuino toolchain on your machine; it does
not contain or redistribute that file.
