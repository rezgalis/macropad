#include <Arduino.h>

#include "keyboard.h"
#include "util.h"
#include "buttons.h"
#include "../board.h"

// Key pins in pad order (board.h). The encoder button is read after them.
static const __code uint8_t key_pins_s[NUM_KEYS] = {
    KEY_PIN_1,
#if NUM_KEYS > 1
    KEY_PIN_2,
#endif
#if NUM_KEYS > 2
    KEY_PIN_3,
#endif
#if NUM_KEYS > 3
    KEY_PIN_4,
#endif
#if NUM_KEYS > 4
    KEY_PIN_5,
#endif
#if NUM_KEYS > 5
    KEY_PIN_6,
#endif
};

#define NUM_INPUTS (NUM_KEYS + 1) // keys, then the encoder button

// Keys that must be held with the encoder button to jump to the bootloader
#define BOOT_COMBO_KEYS (NUM_KEYS < 3 ? NUM_KEYS : 3)

// Last state of each input, 1 = pressed
static uint8_t active_s[NUM_INPUTS];

static uint8_t input_pin(uint8_t input)
{
    return (input < NUM_KEYS) ? key_pins_s[input] : ENCODER_BTN_PIN;
}

// Button setup
void buttons_setup(void)
{
    for (uint8_t i = 0; i < NUM_INPUTS; i++)
    {
        pinMode(input_pin(i), INPUT_PULLUP);
        active_s[i] = 0;
    }
}

void buttons_update(void)
{
    uint8_t combo = 1;

    for (uint8_t i = 0; i < NUM_INPUTS; i++)
    {
        // default PULL HIGH (aka LOW Activate)
        uint8_t now = !digitalRead(input_pin(i));

        if (active_s[i] != now)
        {
            active_s[i] = now;
            // the encoder button is the input after the last key
            keyboard_button_t button = (i < NUM_KEYS) ? (keyboard_button_t)i : BTN_ENC;
            keyboard_press_button(button, now ? BTM_PRESS : BTM_RELEASE);
        }
    }

    if (!active_s[NUM_KEYS])
    {
        combo = 0;
    }
    for (uint8_t i = 0; i < BOOT_COMBO_KEYS; i++)
    {
        if (!active_s[i])
        {
            combo = 0;
        }
    }
    if (combo)
    {
        // go in bootloader mode if the encoder and the first three keys are pressed
        BOOT_now();
    }
}
