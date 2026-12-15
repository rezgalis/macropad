<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- A key chord as text ("ctrl+shift+p"), typed or recorded by pressing it. -->
<script lang="ts">
  import { app } from './state.svelte'

  let { value = $bindable() }: { value: string } = $props()
  let recording = $state(false)

  const NAMED: Record<string, string> = {
    Enter: 'enter', Escape: 'esc', Tab: 'tab', Space: 'space', Backspace: 'backspace', Delete: 'delete',
    Insert: 'insert', Home: 'home', End: 'end', PageUp: 'pageup', PageDown: 'pagedown', ArrowUp: 'up',
    ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', PrintScreen: 'printscreen', Pause: 'pause',
    CapsLock: 'capslock', ContextMenu: 'menu', MediaPlayPause: 'play_pause', MediaTrackNext: 'next_track',
    MediaTrackPrevious: 'prev_track', MediaStop: 'stop', AudioVolumeUp: 'volume_up',
    AudioVolumeDown: 'volume_down', AudioVolumeMute: 'volume_mute',
  }
  const MODIFIERS = ['Control', 'Shift', 'Alt', 'Meta']

  function keyName(e: KeyboardEvent): string | null {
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

  function mods(e: KeyboardEvent): string[] {
    return [e.ctrlKey && 'ctrl', e.shiftKey && 'shift', e.altKey && 'alt', e.metaKey && 'win'].filter(Boolean) as string[]
  }

  let held: string[] = []

  function onKeyDown(e: KeyboardEvent) {
    if (!recording) return
    e.preventDefault()
    e.stopPropagation()
    if (MODIFIERS.includes(e.key)) {
      held = mods(e)
      return
    }
    const key = keyName(e)
    if (key) {
      value = [...mods(e), key].join('+')
      stop()
    }
  }

  function onKeyUp(e: KeyboardEvent) {
    if (!recording) return
    e.preventDefault()
    // Released a modifier without another key: a modifier-only chord, e.g. "win".
    if (MODIFIERS.includes(e.key) && held.length) {
      value = held.join('+')
      stop()
    }
  }

  function start() {
    held = []
    recording = app.recordingChord = true
  }

  function stop() {
    recording = app.recordingChord = false
  }
</script>

<svelte:window onkeydown={onKeyDown} onkeyup={onKeyUp} />

<div class="row chord">
  <input bind:value placeholder="ctrl+shift+p" spellcheck="false" disabled={recording} />
  {#if recording}
    <button class="primary" onclick={stop}>Press keys… (cancel)</button>
  {:else}
    <button onclick={start} title="Press the chord on your keyboard">Record</button>
  {/if}
</div>

<style>
  .chord input {
    width: 190px;
    font-family: Consolas, 'Cascadia Mono', monospace;
  }
</style>
