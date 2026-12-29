// SPDX-License-Identifier: GPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { ChordRecorder } from './chord'

/** Plays "+code" (down) and "-code" (up) steps, with an optional "=key"; returns the first finished chord. */
function record(...steps: string[]): string | null {
  const recorder = new ChordRecorder()
  for (const step of steps) {
    const [code, key = 'Unidentified'] = step.slice(1).split('=')
    const chord = step[0] === '+' ? recorder.down({ code, key }) : recorder.up({ code, key })
    if (chord) return chord
  }
  return null
}

describe('ChordRecorder', () => {
  it('names the side of right modifiers only', () => {
    expect(record('+ControlLeft', '+KeyC')).toBe('ctrl+c')
    expect(record('+ControlRight', '+KeyC')).toBe('rctrl+c')
    expect(record('+ShiftRight', '+F5')).toBe('rshift+f5')
    expect(record('+AltRight', '+Tab')).toBe('ralt+tab')
    expect(record('+MetaRight', '+KeyD')).toBe('rwin+d')
  })

  it('writes mixed modifiers in a fixed order', () => {
    expect(record('+ShiftRight', '+ControlLeft', '+KeyP')).toBe('ctrl+rshift+p')
  })

  it('records modifiers on their own', () => {
    expect(record('+ControlRight', '-ControlRight')).toBe('rctrl')
    expect(record('+ControlLeft', '+ShiftLeft', '-ControlLeft')).toBe('ctrl+shift')
  })

  it('drops the left Ctrl that Windows adds to AltGr', () => {
    expect(record('+ControlLeft', '+AltRight=AltGraph', '+KeyE')).toBe('ralt+e')
    expect(record('+ControlLeft', '+AltRight=AltGraph', '-ControlLeft', '-AltRight=AltGraph')).toBe('ralt')
  })

  it('ignores releases of keys it did not see pressed, and forgets on reset', () => {
    expect(record('-ShiftLeft')).toBeNull()
    const recorder = new ChordRecorder()
    recorder.down({ code: 'MetaLeft', key: 'Meta' })
    recorder.reset()
    expect(recorder.down({ code: 'KeyA', key: 'a' })).toBe('a')
  })
})
