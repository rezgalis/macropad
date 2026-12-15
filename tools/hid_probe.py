# SPDX-License-Identifier: GPL-3.0-or-later
"""Talk to the macropad's host link (docs/protocol.md) without the app.

Asks the pad how many keys it has, keeps it in host mode with heartbeats, sets the LEDs, and prints every event.
Ctrl+C sends RELEASE so the pad goes back to fallback at once.

    pip install hidapi
    python tools/hid_probe.py                          # dim blue LEDs, print events
    python tools/hid_probe.py --leds 40,0,0 0,40,0 0,0,40 --effect pulse   # first LEDs; the rest repeat the last
    python tools/hid_probe.py --no-release             # exit without RELEASE: pad falls back after ~3 s
    python tools/hid_probe.py --list                   # list the pad's HID collections and exit
"""

import argparse
import sys
import time

import hid

VID, PID = 0x1209, 0xC55D
USAGE_PAGE = 0xFF00
REPORT_ID = 3
PAYLOAD = 15

CMD_HEARTBEAT, CMD_SET_LEDS, CMD_RELEASE, CMD_GET_INFO = 0x01, 0x02, 0x03, 0x04
EVT_EVENT, EVT_INFO = 0x01, 0x02
EFFECTS = {"solid": 0, "blink": 1, "pulse": 2}
CTRL_ENC_BTN, CTRL_ENC_ROT = 0x10, 0x11
LEDS_PER_REPORT = 4
GAP = 0.015  # the pad handles one OUT report at a time: leave 15 ms between them


def report(cmd, args=()):
    data = [REPORT_ID, cmd, *args]
    return data + [0] * (1 + PAYLOAD - len(data))


def rgb(text):
    parts = [int(p) for p in text.split(",")]
    if len(parts) != 3 or not all(0 <= p <= 255 for p in parts):
        raise argparse.ArgumentTypeError(f"expected R,G,B with 0..255, got {text!r}")
    return parts


def control_name(control):
    if control == CTRL_ENC_BTN:
        return "encoder button"
    if control == CTRL_ENC_ROT:
        return "encoder"
    return f"key {control + 1}" if control < 7 else f"control {control}"


def describe(data):
    if len(data) >= 5 and data[0] == REPORT_ID and data[1] == EVT_INFO:
        return f"info: {data[2]} keys, {data[3]} LEDs, protocol revision {data[4]}"
    if len(data) < 6 or data[0] != REPORT_ID or data[1] != EVT_EVENT:
        return f"unknown report {bytes(data).hex(' ')}"
    control, value, held, seq = data[2], data[3], data[4], data[5]
    if control == CTRL_ENC_ROT:
        action = "clockwise" if value == 1 else "counter-clockwise" if value == 0xFF else f"delta {value}"
    else:
        action = "press" if value == 1 else "release" if value == 0 else f"value {value}"
    return f"seq {seq:3d}  {control_name(control):15s} {action:18s} held={held:08b}"


def set_leds(dev, leds, effect):
    """Sends `leds` (a list of [r, g, b]) in groups of 4, as many reports as needed."""
    for first in range(0, len(leds), LEDS_PER_REPORT):
        group = leds[first:first + LEDS_PER_REPORT]
        group += [[0, 0, 0]] * (LEDS_PER_REPORT - len(group))
        dev.write(report(CMD_SET_LEDS, [first] + [c for led in group for c in led] + [effect]))
        time.sleep(GAP)


def find():
    devices = hid.enumerate(VID, PID)
    vendor = [d for d in devices if d["usage_page"] == USAGE_PAGE]
    return devices, vendor


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--leds", nargs="+", type=rgb, metavar="R,G,B", default=[[0, 0, 24]],
                    help="colours of the first LEDs; the last one fills the rest (up to 6)")
    ap.add_argument("--effect", choices=EFFECTS, default="solid")
    ap.add_argument("--no-release", action="store_true", help="exit without sending RELEASE")
    ap.add_argument("--list", action="store_true", help="list HID collections and exit")
    args = ap.parse_args()

    devices, vendor = find()
    if args.list or not vendor:
        for d in devices:
            print(f"usage_page 0x{d['usage_page']:04X} usage 0x{d['usage']:02X} "
                  f"release {d['release_number']:04X}  {d['path'].decode(errors='replace')}")
        if not devices:
            print(f"no device {VID:04X}:{PID:04X} found")
        elif not vendor:
            print("no vendor collection: the pad runs firmware without the host link (bcdDevice < 2.0.0)")
        return 0 if args.list and vendor else 1

    dev = hid.device()
    dev.open_path(vendor[0]["path"])
    print(f"opened {dev.get_product_string()} (bcdDevice {vendor[0]['release_number']:04X}); Ctrl+C to stop")

    leds = (args.leds + [args.leds[-1]] * 6)[:6]
    dev.write(report(CMD_GET_INFO))
    time.sleep(GAP)
    set_leds(dev, leds, EFFECTS[args.effect])
    last_beat = time.monotonic()
    try:
        while True:
            data = dev.read(1 + PAYLOAD, 100)
            if data:
                print(describe(data))
            if time.monotonic() - last_beat >= 1.0:
                dev.write(report(CMD_HEARTBEAT))
                last_beat = time.monotonic()
    except KeyboardInterrupt:
        pass
    except OSError as e:
        print(f"device error: {e}")
        return 1
    finally:
        if not args.no_release:
            try:
                dev.write(report(CMD_RELEASE))
            except OSError:
                pass
        dev.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
