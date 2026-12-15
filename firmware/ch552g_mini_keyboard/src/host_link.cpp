#include <Arduino.h>
#include "userUsbHidKeyboardMouse/USBHIDKeyboardMouse.h"
#include "auto_mode.h"
#include "led.h"
#include "host_link.h"

#define HOST_TIMEOUT_MS 3000

#define CMD_HEARTBEAT 0x01
#define CMD_SET_LEDS 0x02
#define CMD_RELEASE 0x03
#define CMD_GET_INFO 0x04

#define EVT_EVENT 0x01
#define EVT_INFO 0x02
#define CTRL_ENC_BTN 0x10
#define CTRL_ENC_ROT 0x11
#define HELD_ENC_BTN 0x80 // held bit of the encoder button; keys use bit 0..6
#define PROTOCOL_REVISION 1

static uint8_t active_s = 0;
static uint32_t last_heartbeat_s = 0;
static uint8_t held_s = 0; // buttons pressed in host mode (protocol "held" bits)
static uint8_t seq_s = 0;

static void enter_host(void)
{
  active_s = 1;
  auto_stop();
  led_host(1);
}

static void leave_host(void)
{
  active_s = 0;
  led_host(0);
  led_set_mode(LED_LOOP);
}

static void send_event(uint8_t control, uint8_t value)
{
  for (uint8_t i = 0; i < HOST_REPORT_SIZE; i++)
  {
    HIDHost[i] = 0;
  }
  HIDHost[0] = EVT_EVENT;
  HIDHost[1] = control;
  HIDHost[2] = value;
  HIDHost[3] = held_s;
  HIDHost[4] = seq_s++;
  Host_send();
}

static void send_info(void)
{
  for (uint8_t i = 0; i < HOST_REPORT_SIZE; i++)
  {
    HIDHost[i] = 0;
  }
  HIDHost[0] = EVT_INFO;
  HIDHost[1] = NUM_KEYS;
  HIDHost[2] = NUM_LEDS;
  HIDHost[3] = PROTOCOL_REVISION;
  Host_send();
}

void host_link_update(void)
{
  uint8_t cmd;

  if (HostOutReady)
  {
    IE_USB = 0; // HostOut is written by the USB interrupt
    cmd = HostOut[0];
    if (cmd == CMD_SET_LEDS)
    {
      led_set_host(HostOut[1], &HostOut[2], HostOut[14]);
    }
    HostOutReady = 0;
    IE_USB = 1;

    if (cmd == CMD_HEARTBEAT || cmd == CMD_SET_LEDS)
    {
      last_heartbeat_s = millis();
      if (!active_s)
      {
        enter_host();
      }
    }
    else if (cmd == CMD_RELEASE && active_s)
    {
      leave_host();
    }
    else if (cmd == CMD_GET_INFO)
    {
      send_info();
    }
  }

  if (active_s && (uint32_t)(millis() - last_heartbeat_s) > HOST_TIMEOUT_MS)
  {
    leave_host();
  }
}

uint8_t host_link_active(void)
{
  return active_s;
}

uint8_t host_link_event(keyboard_button_t button, keyboard_button_keyboard_mode_t mode)
{
  uint8_t control;
  uint8_t bit;

  if (button == ENC_CW || button == ENC_CCW)
  {
    if (!active_s)
    {
      return 0;
    }
    send_event(CTRL_ENC_ROT, (button == ENC_CW) ? 1 : 0xFF);
    return 1;
  }

  if (button == BTN_ENC)
  {
    control = CTRL_ENC_BTN;
    bit = HELD_ENC_BTN;
  }
  else
  {
    control = button; // key index
    bit = 1 << button;
  }
  if (mode == BTM_PRESS)
  {
    if (!active_s)
    {
      return 0;
    }
    held_s |= bit;
    send_event(control, 1);
    return 1;
  }
  // a release goes where its press went
  if (!(held_s & bit))
  {
    return 0;
  }
  held_s &= ~bit;
  send_event(control, 0);
  return 1;
}
