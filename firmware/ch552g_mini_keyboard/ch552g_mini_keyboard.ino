#ifndef USER_USB_RAM
#error "Require USB RAM. Go Tools > USB Setting and pick the 2nd option in the dropdown list"
#endif

//lib include
#include "src/neo/neo.h"
#include "src/userUsbHidKeyboardMouse/USBHIDKeyboardMouse.h"

//app include
#include "board.h"
#include "src/auto_mode.h"
#include "src/buttons.h"
#include "src/encoder.h"
#include "src/host_link.h"
#include "src/keyboard.h"
#include "src/led.h"
#include "src/util.h"

// Key count, pins and LED options live in board.h; the NeoPixel pin in src/neo/config.h.

// ===================================================================================
// Main section
// ============================================================================
// Initialize pins
void setup()
{

  // Initialize neopixels
  NEO_init();
  delay(10);
  NEO_clearAll();

  // Go in bootloader more if connected with encoder button pressed
  if (!digitalRead(ENCODER_BTN_PIN))
  {
    for (uint8_t i = 0; i < NUM_LEDS; i++)
    {
      NEO_writeHue(i, NEO_CYAN + (i % 3) * 32, NEO_BRIGHT_KEYS); // cyan, blue, magenta, repeat
    }
    NEO_update();                              // update pixels
    BOOT_now();     // jump to bootloader
  }

  buttons_setup();
  keyboard_setup();
  encoder_setup(ENCODER_A_PIN, ENCODER_B_PIN);
  led_set_mode(LED_LOOP);
  USBInit();
}


//Main loop, read buttons
void loop()
{

  //task update
  host_link_update();
  buttons_update();
  auto_update();
  encoder_update();
  led_update();

  //debouncing
  delay(5); 
}
