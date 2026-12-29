<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- A key chord as text ("ctrl+shift+p"), typed or recorded by pressing it. -->
<script lang="ts">
  import { ChordRecorder } from './chord'
  import { app } from './state.svelte'

  let { value = $bindable() }: { value: string } = $props()
  let recording = $state(false)

  const recorder = new ChordRecorder()

  function onKeyDown(e: KeyboardEvent) {
    if (!recording) return
    e.preventDefault()
    e.stopPropagation()
    finish(recorder.down(e))
  }

  function onKeyUp(e: KeyboardEvent) {
    if (!recording) return
    e.preventDefault()
    finish(recorder.up(e))
  }

  function finish(chord: string | null) {
    if (!chord) return
    value = chord
    stop()
  }

  function start() {
    recorder.reset()
    recording = app.recordingChord = true
  }

  function stop() {
    recorder.reset()
    recording = app.recordingChord = false
  }
</script>

<svelte:window onkeydown={onKeyDown} onkeyup={onKeyUp} onblur={() => recorder.reset()} />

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
