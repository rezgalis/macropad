#pragma once

#include <stdint.h>
#include "keyboard.h"

// Host link: raw events to the app and LED colours from it over HID report 3, see docs/protocol.md

// update task: handle host commands, fall back when the heartbeat stops
void host_link_update(void);

// 1 while the app is sending heartbeats
uint8_t host_link_active(void);

// send a button/encoder event to the host if it belongs there, returns 1 if it did
uint8_t host_link_event(keyboard_button_t button, keyboard_button_keyboard_mode_t mode);
