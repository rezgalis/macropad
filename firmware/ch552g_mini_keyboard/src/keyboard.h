#pragma once

#include <stdint.h>
#include "../board.h"

#define NUM_CONFIGURATION 5

// Keys are 0..NUM_KEYS-1 in pad order; the encoder slots follow, so BTN_4..BTN_6 share
// a value with ENC_CW.. on smaller pads. Only use BTN_n when NUM_KEYS >= n.
typedef enum
{
  BTN_1 = 0,
  BTN_2,
  BTN_3,
  BTN_4,
  BTN_5,
  BTN_6,
  ENC_CW = NUM_KEYS,
  ENC_CCW,
  BTN_ENC,
  BTN_NUM,
}keyboard_button_t;

typedef enum 
{
  BTM_PRESS,
  BTM_RELEASE,
  BTM_CLICK,
}keyboard_button_keyboard_mode_t;


typedef enum 
{
  UP,
  DOWN,
  LEFT,
  RIGH,
  LEFT_CLICK,
  RIGHT_CLICK,
  SCROLL_UP,
  SCROLL_DOWN
}mouse_event_type_t;

typedef struct 
{
  uint8_t type; // mouse_event_type_t
  uint8_t value;
} mouse_event_t;

// The per-button types are kept small: configurations[] holds NUM_CONFIGURATION * BTN_NUM of them.
#define SEQUENCE_MAX 8     // longest inline key sequence (BUTTON_SEQUENCE)
#define MOUSE_EVENTS_MAX 5 // longest mouse event list
 
//Send button sequence with delay, if length is 0, send release when released
typedef struct 
{
  uint8_t sequence[SEQUENCE_MAX]; // array of button presses
  uint8_t length; // length of the array
  uint8_t delay; // ms delay between presses, if 0 keep all buttons pressed
}button_sequence_t;

// Long text typed one character per cycle (BUTTON_AUTO_KEYBOARD). The text lives in flash, once.
typedef struct
{
  const __code uint8_t *text;
  uint8_t length; // number of characters
  uint8_t delay; // ms delay between characters
}button_text_t;

typedef enum 
{
  BUTTON_SEQUENCE, // send button_sequence_t tyoe
  BUTTON_MOUSE,    // send button_mouse_t type
  BUTTON_AUTO_KEYBOARD,    // send continuosly button_text_t type
  BUTTON_AUTO_MOUSE,    // send continuosly button_mouse_t type
  BUTTON_FUNCTION, // send function pointer
  BUTTON_NULL, // dont do nothing
}keyboard_button_type;



//Send button and send release when released
typedef struct 
{
  mouse_event_t mouse_event_sequence[MOUSE_EVENTS_MAX]; // array of mouse event sequences
  uint8_t length; // length of the array
  uint8_t delay; // ms delay between event
  uint8_t keypress; // keypress to send with the mouse event
}button_mouse_t;


typedef struct 
{
  uint8_t type; // keyboard_button_type
  union  // anonymous union
  {
    button_sequence_t sequence;
    button_text_t text;
    button_mouse_t mouse;
    void (*functionPointer)(keyboard_button_keyboard_mode_t mode);
  }function;
}button_function_t;

typedef struct 
{
   button_function_t  button[BTN_NUM];
}keyboard_configuration_t;



// keyboard_press_button is called
void keyboard_press_button( keyboard_button_t button,  keyboard_button_keyboard_mode_t mode);

// keyboard setup 
void keyboard_setup(void);

// keyboard encoder press to enter in menu
void keyboard_press_enc(keyboard_button_keyboard_mode_t mode);

// keyboard menu scroll uo
void button_menu_up(keyboard_button_keyboard_mode_t mode);

// keyboard menu scroll down
void button_menu_down(keyboard_button_keyboard_mode_t mode);

