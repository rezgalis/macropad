<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { api, type Autostart } from './api'
  import { app } from './state.svelte'

  const config = $derived(app.draft!)

  let autostart = $state<Autostart | null>(null)
  let autostartError = $state<string | null>(null)

  onMount(async () => {
    autostart = await api.getAutostart()
  })

  async function setAutostart(enabled: boolean) {
    try {
      autostart = await api.setAutostart(enabled)
      autostartError = null
    } catch (e) {
      autostartError = String(e)
    }
  }

  /** Colour of the active profile in the draft, for the brightness preview. */
  function activeColour(): string {
    const name = app.status?.profile
    return config.profiles.find((p) => p.name === name)?.colour ?? config.profiles[0]?.colour ?? '#ffffff'
  }
</script>

<div class="stack">
  <section class="panel">
    <h2>Startup</h2>
    <label class="check">
      <input
        type="checkbox"
        checked={autostart?.enabled ?? false}
        disabled={!autostart?.supported}
        onchange={(e) => setAutostart(e.currentTarget.checked)}
      />
      Start Macropad when I sign in to Windows
    </label>
    {#if autostart && !autostart.supported}
      <p class="muted hint">Only the installed app can start with Windows; this is a development build.</p>
    {:else}
      <p class="muted hint">Applies right away. It is the same switch as Task Manager → Startup apps.</p>
    {/if}
    {#if autostartError}<p class="error">{autostartError}</p>{/if}
  </section>

  <section class="panel">
    <h2>LEDs</h2>
    <div class="row">
      <label for="brightness">Brightness</label>
      <input
        id="brightness"
        type="range"
        min="1"
        max="100"
        bind:value={config.brightness}
        oninput={() => app.preview(activeColour(), config.brightness)}
      />
      <span class="value">{config.brightness}%</span>
    </div>
    <p class="muted hint">The pad's LEDs are bright: 10–20% suits a desk. Moving the slider previews it on the pad.</p>
  </section>

  <section class="panel">
    <h2>Profiles</h2>
    <div class="row">
      <label for="default">Default profile</label>
      <select id="default" bind:value={config.defaultProfile}>
        {#each config.profiles as p}
          <option value={p.name}>{p.name}</option>
        {/each}
      </select>
      <span class="muted">used when no rule matches</span>
    </div>
  </section>

  <section class="panel">
    <h2>Manual profile switch lasts</h2>
    <div class="choices">
      <label>
        <input type="radio" bind:group={config.overrideUntil} value="app_change" />
        until I switch to another app
      </label>
      <label>
        <input type="radio" bind:group={config.overrideUntil} value="pinned" />
        until I switch back to automatic
      </label>
      <label class="row">
        <input type="radio" bind:group={config.overrideUntil} value="timeout" />
        for
        <input
          type="number"
          min="1"
          class="minutes"
          bind:value={config.overrideMinutes}
          disabled={config.overrideUntil !== 'timeout'}
        />
        minutes
      </label>
    </div>
    <p class="muted hint">
      Applies to switches from the encoder (hold and turn), the tray menu, this window and "Switch profile" actions.
    </p>
  </section>

  <section class="panel">
    <h2>Config file</h2>
    <p class="path">{app.path}</p>
    <div class="row">
      <button onclick={() => api.editConfigFile()}>Open in Notepad</button>
      <button onclick={() => app.load()} disabled={app.dirty} title={app.dirty ? 'Save or discard changes first' : ''}>
        Reload from disk
      </button>
    </div>
    <p class="muted hint">Edits made in the file apply as soon as it is saved, and this window follows them.</p>
  </section>
</div>

<style>
  .stack {
    display: grid;
    gap: 14px;
    max-width: 640px;
  }
  .row label {
    min-width: 110px;
  }
  input[type='range'] {
    width: 260px;
  }
  .value {
    width: 40px;
  }
  .hint {
    font-size: 12px;
    margin: 8px 0 0;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .choices {
    display: grid;
    gap: 6px;
  }
  .choices label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .minutes {
    width: 70px;
  }
  .path {
    font-family: Consolas, 'Cascadia Mono', monospace;
    margin: 0 0 8px;
    word-break: break-all;
  }
</style>
