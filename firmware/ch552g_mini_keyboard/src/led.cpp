#include <Arduino.h>
#include "neo/neo.h"
#include "led.h"

// ===================================================================================
// Color section
// ============================================================================

static enum led_keyboard_mode_t led_mode_s = LED_LOOP;
static int color_hue_s[NUM_LEDS];      // hue value: 0..191 color map
static int curretn_key_s = -1;         // current press key
static uint8_t host_on_s = 0;          // host overlay active
static __xdata uint8_t host_rgb_s[3 * NUM_LEDS]; // host colours, R,G,B per led
static uint8_t host_effect_s = LED_EFFECT_SOLID;

void led_host(uint8_t on)
{
  host_on_s = on;
  for (uint8_t i = 0; i < 3 * NUM_LEDS; i++)
  {
    host_rgb_s[i] = 0; // off until the first SET_LEDS
  }
  host_effect_s = LED_EFFECT_SOLID;
}

void led_set_host(uint8_t first, const __xdata uint8_t *rgb, uint8_t effect)
{
  if (first < NUM_LEDS)
  {
    for (uint8_t k = 0; k < HOST_LEDS_PER_REPORT && first + k < NUM_LEDS; k++)
    {
      for (uint8_t c = 0; c < 3; c++)
      {
        host_rgb_s[(first + k) * 3 + c] = rgb[k * 3 + c];
      }
    }
  }
  host_effect_s = effect;
}

void led_set_hue(uint8_t led, uint8_t hue)
{
  if (led < NUM_LEDS)
  {
    color_hue_s[led] = hue;
  }
}

void led_fill_hue(uint8_t hue)
{
  for (uint8_t i = 0; i < NUM_LEDS; i++)
  {
    color_hue_s[i] = hue;
  }
}

void led_set_color_hue(uint8_t led0, uint8_t led1, uint8_t led2)
{
  led_fill_hue(led2);
  led_set_hue(0, led0);
  led_set_hue(1, led1);
}

void led_set_mode(enum led_keyboard_mode_t mode)
{
  led_mode_s = mode;
  switch (mode)
  {
  case LED_LOOP:
    // hues 32 apart: a full rainbow across six LEDs
    for (uint8_t i = 0; i < NUM_LEDS; i++)
    {
      color_hue_s[i] = (i * NEO_YEL) % (NEO_WHITE + 1);
    }
    break;
  }
}

// if in loop mode, change color to pressed key
void led_presskey(int key)
{
  curretn_key_s = key;
}

// brightness 0..255 for the host effect
static uint8_t host_level(void)
{
  uint8_t t;
  switch (host_effect_s)
  {
  case LED_EFFECT_BLINK:
    return (millis() & 512) ? 0 : 255; // 1024 ms period
  case LED_EFFECT_PULSE:
    t = millis() >> 3; // triangle wave, 2048 ms period
    return (t & 0x80) ? (uint8_t)~(t << 1) : (uint8_t)(t << 1);
  default:
    return 255;
  }
}

static void led_update_host(void)
{
  uint8_t level = host_level();
  for (uint8_t led = 0; led < NUM_LEDS; led++)
  {
    if (curretn_key_s == led)
    {
      NEO_writeColor(led, 255, 255, 255);
    }
    else
    {
      NEO_writeColor(led,
                     ((uint16_t)host_rgb_s[led * 3 + 0] * level) >> 8,
                     ((uint16_t)host_rgb_s[led * 3 + 1] * level) >> 8,
                     ((uint16_t)host_rgb_s[led * 3 + 2] * level) >> 8);
    }
  }
  NEO_update();
}

void led_update()
{
  if (host_on_s)
  {
    led_update_host();
    return;
  }
#if FALLBACK_RAINBOW
  if (led_mode_s == LED_LOOP)
  {
    for (int i = 0; i < NUM_LEDS; i++)
    {
      color_hue_s[i] += 1;
      if (color_hue_s[i] > 191)
      {
        color_hue_s[i] = 0;
      }
    }
  }
#endif
  for (int led = 0; led < NUM_LEDS; led++)
  {
    if (curretn_key_s == led)
    {
      NEO_writeColor(led, 255, 255, 255);
    }
#if !FALLBACK_RAINBOW
    else if (led_mode_s == LED_LOOP)
    {
      NEO_writeColor(led, 0, 0, 0); // idle: dark
    }
#endif
    else
    {
      NEO_writeHue(led, color_hue_s[led], NEO_BRIGHT_KEYS);
    }
  }

  NEO_update();
}
