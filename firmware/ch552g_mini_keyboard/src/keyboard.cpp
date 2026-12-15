#include <Arduino.h>
#include "userUsbHidKeyboardMouse/USBHIDKeyboardMouse.h"
#include "auto_mode.h"
#include "led.h"
#include "host_link.h"
#include "keyboard.h"
#include "../configuration.h"

#define MENU_CONF NUM_CONFIGURATION - 1

static int current_mode_s = 0;                                       // current mode of keyboard
static int menu_mode_s = 0;                                          // during menu coice


static void set_menu_led(void);
static void enter_menu(void);
static void keyboard_press_mode_1(keyboard_button_t button, keyboard_button_keyboard_mode_t mode);
static void keyboard_press_mode_2(keyboard_button_t button, keyboard_button_keyboard_mode_t mode);
static void keyboard_press_auto(keyboard_button_t button, keyboard_button_keyboard_mode_t mode);
static void keyboard_press_menu(keyboard_button_t button, keyboard_button_keyboard_mode_t mode);

// ===================================================================================
// create keyboard configuration
// ===================================================================================

const button_function_t button_function_null = {
    .type = BUTTON_NULL};

// ===================================================================================
// Menu section
// ===================================================================================

static void set_menu_led(void)
{

  int led_index = menu_mode_s % NUM_LEDS;
  int color_background = NEO_CYAN + (menu_mode_s / NUM_LEDS) * 32;

  led_set_mode(LED_FIX);
  led_fill_hue(color_background);
  led_set_hue(led_index, NEO_RED);
}

void keyboard_press_enc(keyboard_button_keyboard_mode_t mode)
{
  if (mode == BTM_PRESS)
  {
    auto_set_cycle(button_function_null);
    menu_mode_s = current_mode_s;
    current_mode_s = MENU_CONF;
    set_menu_led();
  }
  if (mode == BTM_RELEASE)
  {
    current_mode_s = menu_mode_s;
    led_set_mode(LED_LOOP);
  }
}

void button_menu_up(keyboard_button_keyboard_mode_t mode)
{
  if (mode == BTM_CLICK)
  {
    if (menu_mode_s >= MENU_CONF - 1)
    {
      menu_mode_s = MENU_CONF - 1;
    }
    else
    {
      menu_mode_s++;
    }
    set_menu_led();
  }
}

void button_menu_down(keyboard_button_keyboard_mode_t mode)
{
  if (mode == BTM_CLICK)
  {
    if (menu_mode_s <= 0)
    {
      menu_mode_s = 0;
    }
    else
    {
      menu_mode_s--;
    }
    set_menu_led();
  }
}

static void keyboard_run_key_sequence(button_sequence_t sequence, keyboard_button_keyboard_mode_t mode)
{
  if (mode == BTM_RELEASE)
  {
    return;
  }

  for (uint8_t i = 0; i < sequence.length; i++)
  {
    Keyboard_press(sequence.sequence[i]);
    delay(10);
    if (sequence.delay > 0)
    {
      Keyboard_release(sequence.sequence[i]);
      delay(sequence.delay);
    }
  }
  Keyboard_releaseAll();
}

static void keyboard_run_mouse_sequence(button_mouse_t sequence, keyboard_button_keyboard_mode_t mode)
{
  if (mode == BTM_RELEASE)
  {
    return;
  }
  if (sequence.keypress > 0)
  {
    Keyboard_press(sequence.keypress);
    delay(30);
  }
  for (uint8_t i = 0; i < sequence.length; i++)
  {
    switch (sequence.mouse_event_sequence[i].type)
    {
    case UP:
      Mouse_move(0, -sequence.mouse_event_sequence[i].value);
      break;
    case DOWN:
      Mouse_move(0, sequence.mouse_event_sequence[i].value);
      break;
    case LEFT:
      Mouse_move(-sequence.mouse_event_sequence[i].value, 0);
      break;
    case RIGH:
      Mouse_move(sequence.mouse_event_sequence[i].value, 0);
      break;
    case LEFT_CLICK:
      Mouse_click(MOUSE_LEFT);
      break;
    case RIGHT_CLICK:
      Mouse_click(MOUSE_RIGHT);
      break;
    case SCROLL_UP:
      Mouse_scroll(sequence.mouse_event_sequence[i].value);
      break;
    case SCROLL_DOWN:
      Mouse_scroll(-sequence.mouse_event_sequence[i].value);
      break;
    default:
      break;
    }
    if (sequence.keypress > 0)
    {
      Keyboard_releaseAll();
    }
    delay(sequence.delay);
  }
}

void keyboard_press_button(keyboard_button_t button, keyboard_button_keyboard_mode_t mode)
{
  if (button < NUM_KEYS)
  {
    if (mode == BTM_PRESS)
    {
      led_presskey(button);
    }
    else
    {
      led_presskey(-1);
    }
  }

  // host mode: the app maps the event, skip the built-in configuration
  if (host_link_event(button, mode))
  {
    return;
  }

  switch (configurations[current_mode_s].button[button].type)
  {
  case BUTTON_SEQUENCE:
    keyboard_run_key_sequence(configurations[current_mode_s].button[button].function.sequence, mode);
    break;
  case BUTTON_MOUSE:
    keyboard_run_mouse_sequence(configurations[current_mode_s].button[button].function.mouse, mode);
    break;
  case BUTTON_AUTO_KEYBOARD:
    if (mode == BTM_PRESS)
    {
      auto_set_cycle(configurations[current_mode_s].button[button]);
    }
    break;
  case BUTTON_AUTO_MOUSE:
    if (mode == BTM_PRESS)
    {
      auto_set_cycle(configurations[current_mode_s].button[button]);
    }
    break;
  case BUTTON_FUNCTION:
    configurations[current_mode_s].button[button].function.functionPointer(mode);
    break;
  case BUTTON_NULL:
    if (mode == BTM_PRESS)
    {
      auto_set_cycle(configurations[current_mode_s].button[button]);
    }
    break;
  default:
    break;
  }
}

void keyboard_setup()
{

}