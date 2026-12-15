// SPDX-License-Identifier: GPL-3.0-or-later
// The config file format (see app/README.md) and an editable form of it. The backend validates on save,
// so this only has to round-trip faithfully, not catch every mistake.

// ---- file format ----

type FileAction = string | Record<string, unknown>
type FileBinding = FileAction | FileAction[]

interface FileProfile {
  name: string
  colour: string
  effect?: Effect
  controls?: Partial<Record<ControlKey, FileBinding>>
}

interface FileRule {
  profile: string
  exe?: string | string[]
  title?: string
  time?: string
  days?: string[]
}

interface FileConfig {
  brightness?: number
  override?: { until: OverrideUntil; minutes?: number }
  default_profile: string
  profiles: FileProfile[]
  rules?: FileRule[]
}

// ---- editable form ----

export type Effect = 'solid' | 'blink' | 'pulse'
export type OverrideUntil = 'app_change' | 'pinned' | 'timeout'

/** The pad's keys, in pad order. A pad with fewer keys ignores the higher ones. */
export const KEY_CONTROLS = ['button1', 'button2', 'button3', 'button4', 'button5', 'button6'] as const
export const CONTROLS = [...KEY_CONTROLS, 'encoder_press', 'encoder_cw', 'encoder_ccw'] as const
export type ControlKey = (typeof CONTROLS)[number]
/** Keys report a release; encoder rotation and click do not. */
export const isKey = (c: ControlKey): boolean => (KEY_CONTROLS as readonly string[]).includes(c)
export const CONTROL_NAMES: Record<ControlKey, string> = {
  button1: 'Button 1',
  button2: 'Button 2',
  button3: 'Button 3',
  button4: 'Button 4',
  button5: 'Button 5',
  button6: 'Button 6',
  encoder_press: 'Encoder click',
  encoder_cw: 'Encoder clockwise',
  encoder_ccw: 'Encoder counter-clockwise',
}

export const ACTION_KINDS = [
  'keys', 'hold', 'text', 'click', 'scroll', 'hscroll', 'run', 'open', 'shell', 'profile', 'auto', 'none',
] as const
export type ActionKind = (typeof ACTION_KINDS)[number]
export const ACTION_NAMES: Record<ActionKind, string> = {
  keys: 'Press keys',
  hold: 'Hold keys while held',
  text: 'Type text',
  click: 'Mouse click',
  scroll: 'Scroll',
  hscroll: 'Scroll sideways',
  run: 'Run program',
  open: 'Open URL / file',
  shell: 'Shell command',
  profile: 'Switch profile',
  auto: 'Automatic profile',
  none: 'Nothing',
}

/** `value` holds the main argument as text; `args` only matters for `run`. */
export interface EditAction {
  kind: ActionKind
  value: string
  args: string
}

export interface EditProfile {
  name: string
  colour: string
  effect: Effect
  controls: Record<ControlKey, EditAction[]>
}

export interface EditRule {
  profile: string
  exe: string[]
  title: string
  timeFrom: string
  timeTo: string
  days: string[]
}

export interface EditConfig {
  brightness: number
  overrideUntil: OverrideUntil
  overrideMinutes: number
  defaultProfile: string
  profiles: EditProfile[]
  rules: EditRule[]
}

export const DAYS = ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'] as const

export function newAction(kind: ActionKind = 'keys'): EditAction {
  const value = kind === 'click' ? 'left' : kind === 'scroll' || kind === 'hscroll' ? '1' : ''
  return { kind, value, args: '' }
}

export function newProfile(name: string): EditProfile {
  return {
    name,
    colour: '#40c080',
    effect: 'solid',
    controls: Object.fromEntries(CONTROLS.map((c) => [c, []])) as unknown as Record<ControlKey, EditAction[]>,
  }
}

export function newRule(profile: string): EditRule {
  return { profile, exe: [], title: '', timeFrom: '', timeTo: '', days: [] }
}

// ---- conversion ----

function asList<T>(v: T | T[] | undefined): T[] {
  return v === undefined ? [] : Array.isArray(v) ? v : [v]
}

/** Splits `a "b c" d` into `a`, `b c`, `d`. */
export function splitArgs(s: string): string[] {
  return [...s.matchAll(/"([^"]*)"|(\S+)/g)].map((m) => m[1] ?? m[2])
}

function joinArgs(args: string[]): string {
  return args.map((a) => (/\s/.test(a) || a === '' ? `"${a}"` : a)).join(' ')
}

function actionFromFile(a: FileAction): EditAction {
  if (typeof a === 'string') return { kind: (a === 'auto' ? 'auto' : 'none'), value: '', args: '' }
  const [kind, value] = Object.entries(a)[0] ?? ['none', '']
  if (kind === 'run' && Array.isArray(value)) {
    const [program = '', ...args] = value.map(String)
    return { kind: 'run', value: program, args: joinArgs(args) }
  }
  return { kind: kind as ActionKind, value: String(value ?? ''), args: '' }
}

function actionToFile(a: EditAction): FileAction {
  switch (a.kind) {
    case 'auto':
    case 'none':
      return a.kind
    case 'scroll':
    case 'hscroll':
      return { [a.kind]: Number.parseInt(a.value, 10) || 0 }
    case 'run': {
      const args = splitArgs(a.args)
      return { run: args.length ? [a.value, ...args] : a.value }
    }
    default:
      return { [a.kind]: a.value }
  }
}

export function fromFile(text: string): EditConfig {
  const f = JSON.parse(text) as FileConfig
  return {
    brightness: f.brightness ?? 15,
    overrideUntil: f.override?.until ?? 'app_change',
    overrideMinutes: f.override?.minutes ?? 30,
    defaultProfile: f.default_profile ?? '',
    profiles: (f.profiles ?? []).map((p) => ({
      name: p.name,
      colour: p.colour,
      effect: p.effect ?? 'solid',
      controls: Object.fromEntries(
        CONTROLS.map((c) => [c, asList(p.controls?.[c]).map(actionFromFile)]),
      ) as unknown as Record<ControlKey, EditAction[]>,
    })),
    rules: (f.rules ?? []).map((r) => {
      const [timeFrom = '', timeTo = ''] = r.time?.split('-').map((t) => t.trim()) ?? []
      return { profile: r.profile, exe: asList(r.exe), title: r.title ?? '', timeFrom, timeTo, days: r.days ?? [] }
    }),
  }
}

/** Serialises in the same shape as the hand-written starter config: single items stay single, empties are left out. */
export function toFile(c: EditConfig): string {
  const file: FileConfig = {
    brightness: c.brightness,
    override: c.overrideUntil === 'timeout' ? { until: 'timeout', minutes: c.overrideMinutes } : { until: c.overrideUntil },
    default_profile: c.defaultProfile,
    profiles: c.profiles.map((p) => {
      const controls: Partial<Record<ControlKey, FileBinding>> = {}
      for (const key of CONTROLS) {
        const actions = p.controls[key].map(actionToFile)
        if (actions.length) controls[key] = actions.length === 1 ? actions[0] : actions
      }
      const out: FileProfile = { name: p.name, colour: p.colour }
      if (p.effect !== 'solid') out.effect = p.effect
      out.controls = controls
      return out
    }),
    rules: c.rules.map((r) => {
      const out: FileRule = { profile: r.profile }
      const exe = r.exe.filter((e) => e.trim())
      if (exe.length) out.exe = exe.length === 1 ? exe[0] : exe
      if (r.title.trim()) out.title = r.title
      if (r.timeFrom && r.timeTo) out.time = `${r.timeFrom}-${r.timeTo}`
      if (r.days.length) out.days = DAYS.filter((d) => r.days.includes(d))
      return out
    }),
  }
  return JSON.stringify(file, null, 2) + '\n'
}

/** Points every reference to profile `from` at `to`. */
export function renameProfile(c: EditConfig, from: string, to: string) {
  if (from === to) return
  if (c.defaultProfile === from) c.defaultProfile = to
  for (const r of c.rules) if (r.profile === from) r.profile = to
  for (const p of c.profiles)
    for (const key of CONTROLS) for (const a of p.controls[key]) if (a.kind === 'profile' && a.value === from) a.value = to
}

/** Removes profile `name` and everything that points at it. The default profile cannot be removed. */
export function removeProfile(c: EditConfig, name: string) {
  if (c.defaultProfile === name) return
  c.profiles = c.profiles.filter((p) => p.name !== name)
  c.rules = c.rules.filter((r) => r.profile !== name)
  for (const p of c.profiles)
    for (const key of CONTROLS)
      p.controls[key] = p.controls[key].map((a) => (a.kind === 'profile' && a.value === name ? newAction('none') : a))
}

/** `volume_up` reads better as `volume up` on the pad diagram. */
function keyLabel(chord: string): string {
  return chord ? chord.replaceAll('_', ' ') : '…'
}

export function describeAction(a: EditAction): string {
  switch (a.kind) {
    case 'keys':
      return keyLabel(a.value)
    case 'hold':
      return `hold ${keyLabel(a.value)}`
    case 'text':
      return `“${a.value.length > 14 ? a.value.slice(0, 14) + '…' : a.value}”`
    case 'click':
      return `${a.value} click`
    case 'scroll':
      return `scroll ${Number(a.value) >= 0 ? '↑' : '↓'}${Math.abs(Number(a.value) || 0)}`
    case 'hscroll':
      return `scroll ${Number(a.value) >= 0 ? '→' : '←'}${Math.abs(Number(a.value) || 0)}`
    case 'run':
      return `run ${a.value.split(/[\\/]/).pop()}`
    case 'open':
      return `open ${a.value.replace(/^https?:\/\//, '')}`
    case 'shell':
      return 'shell'
    case 'profile':
      return `→ ${a.value}`
    case 'auto':
      return '→ automatic'
    case 'none':
      return '—'
  }
}

export function describeBinding(actions: EditAction[]): string {
  return actions.length ? actions.map(describeAction).join(', ') : 'not set'
}

export function hexToRgb(hex: string): [number, number, number] {
  const n = Number.parseInt(hex.replace('#', ''), 16) || 0
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255]
}
