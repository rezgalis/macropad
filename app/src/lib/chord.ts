// SPDX-License-Identifier: GPL-3.0-or-later
// Turns key events into chord text ("ctrl+shift+p"). Key names are those of `actions.rs`.

export type KeyEvent = Pick<KeyboardEvent, 'code' | 'key'>

const NAMED: Record<string, string> = {
  Enter: 'enter', Escape: 'esc', Tab: 'tab', Space: 'space', Backspace: 'backspace', Delete: 'delete',
  Insert: 'insert', Home: 'home', End: 'end', PageUp: 'pageup', PageDown: 'pagedown', ArrowUp: 'up',
  ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', PrintScreen: 'printscreen', Pause: 'pause',
  CapsLock: 'capslock', ContextMenu: 'menu', MediaPlayPause: 'play_pause', MediaTrackNext: 'next_track',
  MediaTrackPrevious: 'prev_track', MediaStop: 'stop', AudioVolumeUp: 'volume_up',
  AudioVolumeDown: 'volume_down', AudioVolumeMute: 'volume_mute',
}

/** By `KeyboardEvent.code`, in the order they are written. Only right-side keys name their side. */
const MODIFIERS: Record<string, string> = {
  ControlLeft: 'ctrl', ControlRight: 'rctrl', ShiftLeft: 'shift', ShiftRight: 'rshift',
  AltLeft: 'alt', AltRight: 'ralt', MetaLeft: 'win', MetaRight: 'rwin',
}

function keyName(e: KeyEvent): string | null {
  const code = e.code
  if (NAMED[code]) return NAMED[code]
  let m = /^Key([A-Z])$/.exec(code)
  if (m) return m[1].toLowerCase()
  m = /^Digit(\d)$/.exec(code)
  if (m) return m[1]
  m = /^Numpad(\d)$/.exec(code)
  if (m) return `num${m[1]}`
  m = /^F(\d{1,2})$/.exec(code)
  if (m) return `f${m[1]}`
  if (e.key === '+') return 'plus'
  if (e.key.length === 1) return e.key.toLowerCase()
  return null
}

/** Feed it key events; `down` and `up` return the chord once it is complete. */
export class ChordRecorder {
  private held = new Set<string>()

  /** Forgets held modifiers, e.g. when their release went to another window. */
  reset() {
    this.held.clear()
  }

  down(e: KeyEvent): string | null {
    if (MODIFIERS[e.code]) {
      // On AltGr layouts Windows sends a made-up left Ctrl before AltGr.
      if (e.code === 'AltRight' && e.key === 'AltGraph') this.held.delete('ControlLeft')
      this.held.add(e.code)
      return null
    }
    const key = keyName(e)
    return key && [...this.modifiers(), key].join('+')
  }

  /** Releasing a modifier without another key gives a modifier-only chord, e.g. "win". */
  up(e: KeyEvent): string | null {
    return this.held.has(e.code) ? this.modifiers().join('+') : null
  }

  private modifiers(): string[] {
    return Object.keys(MODIFIERS).filter((code) => this.held.has(code)).map((code) => MODIFIERS[code])
  }
}
