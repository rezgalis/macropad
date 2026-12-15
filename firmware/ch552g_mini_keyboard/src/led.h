#pragma once
#include <stdint.h>
#include "../board.h"

// Key colors (hue value: 0..191)
#define NEO_RED 0    // red
#define NEO_YEL 32   // yellow
#define NEO_GREEN 64 // green
#define NEO_CYAN 96  // cyan
#define NEO_BLUE 128 // blue
#define NEO_MAG 160  // magenta
#define NEO_WHITE 191  // white
#define NEO_BRIGHT_KEYS 2

enum led_keyboard_mode_t
{
  LED_LOOP,
  LED_FIX,
  LED_BLINK
};

// host LED effects (SET_LEDS byte 14)
#define LED_EFFECT_SOLID 0
#define LED_EFFECT_BLINK 1
#define LED_EFFECT_PULSE 2

// LEDs carried by one SET_LEDS report
#define HOST_LEDS_PER_REPORT 4

// change led mode. LED_LOOP is the idle look: a rainbow, or dark when FALLBACK_RAINBOW is 0 (board.h)
void led_set_mode(enum led_keyboard_mode_t mode);

// set led color in FIX mode: the first three LEDs, and every other LED takes led2's color
void led_set_color_hue(uint8_t led0, uint8_t led1, uint8_t led2);

// set one LED's color in FIX mode
void led_set_hue(uint8_t led, uint8_t hue);

// set every LED to one color in FIX mode
void led_fill_hue(uint8_t hue);

// host overlay on/off: while on, show the app's colours (see docs/protocol.md) over the fallback modes
void led_host(uint8_t on);

// set host colours: R,G,B for up to HOST_LEDS_PER_REPORT LEDs starting at LED `first`, and the effect
void led_set_host(uint8_t first, const __xdata uint8_t *rgb, uint8_t effect);

// update led task
void led_update();

//if in loop mode, change color to pressed key
void led_presskey(int key);
