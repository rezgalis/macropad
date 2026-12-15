// SPDX-License-Identifier: GPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import starter from '../../src-tauri/src/default_config.json?raw'
import { CONTROLS, fromFile, isKey, KEY_CONTROLS, newAction, newProfile, removeProfile, renameProfile, splitArgs, toFile } from './config'


describe('config round trip', () => {
  it('keeps the starter config as it is', () => {
    expect(JSON.parse(toFile(fromFile(starter)))).toEqual(JSON.parse(starter))
  })

  it('keeps every action form', () => {
    const text = JSON.stringify({
      brightness: 20,
      override: { until: 'timeout', minutes: 5 },
      default_profile: 'A',
      profiles: [
        {
          name: 'A',
          colour: '#102030',
          effect: 'pulse',
          controls: {
            button1: [{ keys: 'ctrl+c' }, { hold: 'ctrl+space' }],
            button2: { text: 'hi\nthere' },
            button3: { run: ['notepad.exe', 'my file.txt', '-x'] },
            encoder_press: 'auto',
            encoder_cw: { scroll: -2 },
            encoder_ccw: { profile: 'A' },
          },
        },
      ],
      rules: [{ profile: 'A', exe: ['a.exe', 'b.exe'], title: 'x|y', time: '22:00-06:00', days: ['mon', 'sun'] }],
    })
    expect(JSON.parse(toFile(fromFile(text)))).toEqual(JSON.parse(text))
  })

  it('drops empty fields and unwraps single items', () => {
    const c = fromFile(starter)
    c.rules[1].exe = ['chrome.exe']
    c.rules[1].timeFrom = '09:00' // without timeTo: no time window
    c.profiles[0].controls.button1 = []
    const out = JSON.parse(toFile(c))
    expect(out.rules[1]).toEqual({ profile: 'Browser', exe: 'chrome.exe' })
    expect(out.profiles[0].controls.button1).toBeUndefined()
  })
})

describe('profile references', () => {
  it('renames everywhere', () => {
    const c = fromFile(starter)
    c.profiles[0].controls.button1 = [{ ...newAction('profile'), value: 'Teams' }]
    renameProfile(c, 'Teams', 'Calls')
    expect(c.rules[2].profile).toBe('Calls')
    expect(c.profiles[0].controls.button1[0].value).toBe('Calls')
    renameProfile(c, 'Default', 'Base')
    expect(c.defaultProfile).toBe('Base')
  })

  it('removes a profile with its rules and switch actions', () => {
    const c = fromFile(starter)
    c.profiles[0].controls.button1 = [{ ...newAction('profile'), value: 'Teams' }]
    removeProfile(c, 'Teams')
    expect(c.profiles.map((p) => p.name)).not.toContain('Teams')
    expect(c.rules.map((r) => r.profile)).not.toContain('Teams')
    expect(c.profiles[0].controls.button1[0].kind).toBe('none')
    removeProfile(c, 'Default') // the default stays
    expect(c.profiles.map((p) => p.name)).toContain('Default')
  })
})

it('splits arguments with quotes', () => {
  expect(splitArgs('a "b c" d')).toEqual(['a', 'b c', 'd'])
  expect(splitArgs('')).toEqual([])
})

describe('six keys', () => {
  it('gives every profile a slot per key and for the encoder', () => {
    expect(KEY_CONTROLS).toHaveLength(6)
    expect(Object.keys(newProfile('X').controls)).toEqual([...CONTROLS])
    expect(CONTROLS.filter(isKey)).toEqual([...KEY_CONTROLS])
  })

  it('round-trips keys 4 to 6', () => {
    const text = JSON.stringify({
      default_profile: 'A',
      profiles: [{ name: 'A', colour: '#000000', controls: { button4: { keys: 'ctrl+x' }, button6: 'auto' } }],
    })
    const c = fromFile(text)
    expect(c.profiles[0].controls.button4[0].value).toBe('ctrl+x')
    expect(c.profiles[0].controls.button5).toEqual([])
    const out = JSON.parse(toFile(c))
    expect(out.profiles[0].controls).toEqual({ button4: { keys: 'ctrl+x' }, button6: 'auto' })
  })
})

