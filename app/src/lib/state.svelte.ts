// SPDX-License-Identifier: GPL-3.0-or-later
// App-wide state: backend status, activity log, and the config draft being edited.
import { api, events, type Status } from './api'
import { fromFile, hexToRgb, toFile, type EditConfig } from './config'

const MAX_LOG = 200

class AppState {
  firmware = $state<string | null>(null)
  /** Keys on the pad, as the pad reported them; null until a pad has connected. */
  keys = $state<number | null>(null)
  status = $state<Status | null>(null)
  log = $state<{ time: string; text: string }[]>([])

  path = $state('')
  /** File text as loaded, sent back on save so the backend can detect edits made elsewhere. */
  private base = ''
  /** `base` in the editor's own formatting, to tell whether the draft has changes. */
  private savedText = $state('')
  draft = $state<EditConfig | null>(null)
  loadError = $state<string | null>(null)
  saveError = $state<string | null>(null)
  saving = $state(false)
  /** A ChordInput is capturing keys, so app shortcuts stay quiet. */
  recordingChord = $state(false)
  dirty = $derived(this.draft !== null && toFile(this.draft) !== this.savedText)

  private configVersion = -1

  async init() {
    await events.pad((e) => {
      switch (e.type) {
        case 'connected':
          this.firmware = e.firmware
          this.addLog(`pad connected (firmware ${e.firmware})`)
          break
        case 'info':
          this.keys = e.keys
          this.addLog(`pad has ${e.keys} keys`)
          break
        case 'outdated':
          this.addLog(`pad firmware ${e.firmware} is too old for this app: reflash it`)
          break
        case 'disconnected':
          this.firmware = null
          this.addLog('pad disconnected')
          break
      }
    })
    await events.status((s) => this.onStatus(s))
    await events.log((line) => this.addLog(line))
    const snap = await api.snapshot()
    this.firmware = snap.firmware
    this.keys = snap.keys
    if (snap.status) this.onStatus(snap.status)
    await this.load()
  }

  private onStatus(s: Status) {
    this.status = s
    // The file was (re)loaded by the engine, e.g. after an edit in Notepad: follow it unless there are unsaved edits.
    if (this.configVersion !== -1 && s.config_version !== this.configVersion && !this.dirty) void this.load()
    this.configVersion = s.config_version
  }

  addLog(text: string) {
    this.log.unshift({ time: new Date().toLocaleTimeString(), text })
    if (this.log.length > MAX_LOG) this.log.length = MAX_LOG
  }

  async load() {
    try {
      const { path, text } = await api.loadConfig()
      this.path = path
      this.base = text
      this.draft = fromFile(text)
      this.savedText = toFile(this.draft)
      this.loadError = null
      this.saveError = null
    } catch (e) {
      this.draft = null
      this.loadError = e instanceof SyntaxError ? `config.json is not valid JSON: ${e.message}` : String(e)
    }
  }

  async save() {
    if (!this.draft) return
    const text = toFile(this.draft)
    this.saving = true
    try {
      await api.saveConfig(text, this.base)
      this.base = text
      this.savedText = text
      this.saveError = null
    } catch (e) {
      this.saveError = String(e)
    } finally {
      this.saving = false
    }
  }

  discard() {
    void this.load()
  }

  /** Shows `hex` on the pad for a moment, at the draft's brightness. */
  preview(hex: string, brightness = this.draft?.brightness ?? 15) {
    void api.previewColour(hexToRgb(hex), brightness)
  }
}

export const app = new AppState()
