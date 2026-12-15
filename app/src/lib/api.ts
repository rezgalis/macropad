// SPDX-License-Identifier: GPL-3.0-or-later
// Calls into the Rust backend (src-tauri/src/lib.rs) and the events it emits.
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export interface Status {
  profile: string
  colour: [number, number, number]
  reason: string
  manual: boolean
  profiles: string[]
  exe: string
  title: string
  config_path: string
  config_error: string | null
  config_version: number
}

export interface Snapshot {
  firmware: string | null
  /** Keys the pad reported; kept after it is unplugged. */
  keys: number | null
  status: Status | null
}

export interface AppWindow {
  exe: string
  title: string
}

export interface Autostart {
  /** False in dev builds. */
  supported: boolean
  enabled: boolean
}

export type PadEvent =
  | { type: 'connected'; firmware: string }
  | { type: 'info'; keys: number; leds: number }
  | { type: 'outdated'; firmware: string }
  | { type: 'disconnected' }

export const api = {
  snapshot: () => invoke<Snapshot>('snapshot'),
  loadConfig: () => invoke<{ path: string; text: string }>('load_config'),
  saveConfig: (text: string, base: string) => invoke<void>('save_config', { text, base }),
  previewColour: (colour: [number, number, number], brightness: number) =>
    invoke<void>('preview_colour', { colour, brightness }),
  setProfile: (profile: string | null) => invoke<void>('set_profile', { profile }),
  runningApps: () => invoke<AppWindow[]>('running_apps'),
  editConfigFile: () => invoke<void>('edit_config_file'),
  getAutostart: () => invoke<Autostart>('get_autostart'),
  setAutostart: (enabled: boolean) => invoke<Autostart>('set_autostart', { enabled }),
}

export const events = {
  pad: (f: (e: PadEvent) => void): Promise<UnlistenFn> => listen<PadEvent>('pad', (e) => f(e.payload)),
  status: (f: (s: Status) => void): Promise<UnlistenFn> => listen<Status>('status', (e) => f(e.payload)),
  log: (f: (line: string) => void): Promise<UnlistenFn> => listen<string>('log', (e) => f(e.payload)),
}
