// ===================================================================================
// Board setup: the one file to edit for another pad. Everything else follows from it.
//
// NUM_KEYS and FALLBACK_RAINBOW can also be set when building, without editing this file:
//   .\build.ps1 -Keys 3 -Rainbow 0
// Pins use Arduino numbering: 11 = P1.1, 17 = P1.7, 32 = P3.2, and so on.
// ===================================================================================

#pragma once

// Number of keys on the pad (the encoder is separate). One LED per key, in key order.
#ifndef NUM_KEYS
#define NUM_KEYS 6
#endif

// What the LEDs do while no app is connected (fallback mode):
//   1 = slow rainbow, 0 = dark. Key-press, menu and auto-mode colours show either way.
#ifndef FALLBACK_RAINBOW
#define FALLBACK_RAINBOW 1
#endif

// ---- wiring --------------------------------------------------------------------
// Reference 6-key + encoder pad (https://github.com/denniswjpg/padkit). A 3-key pad
// uses the first three. Key 4 is P1.5, which is also the ROM bootloader strap pin.
#define KEY_PIN_1 11
#define KEY_PIN_2 17
#define KEY_PIN_3 16
#define KEY_PIN_4 15
#define KEY_PIN_5 14
#define KEY_PIN_6 32

#define ENCODER_BTN_PIN 33
#define ENCODER_A_PIN 31
#define ENCODER_B_PIN 30

// NeoPixel data pin is PIN_NEO in src/neo/config.h (P3.4).

// ---- derived, do not edit ----------------------------------------------------------
#define MAX_KEYS 6
#if NUM_KEYS < 1 || NUM_KEYS > MAX_KEYS
#error "NUM_KEYS must be 1..6: the pad has pins for six keys"
#endif
#define NUM_LEDS NUM_KEYS
