<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import { api } from './api'
  import { app } from './state.svelte'

  const s = $derived(app.status)
</script>

<div class="grid">
  <section class="panel">
    <h2>Active profile</h2>
    {#if s}
      <div class="current">
        <span class="big-swatch" style:background={`rgb(${s.colour.join(',')})`}></span>
        <div>
          <div class="name">{s.profile}</div>
          <div class="muted">{s.reason}</div>
        </div>
      </div>
      <dl>
        <dt>Window</dt>
        <dd title={s.title}>{s.exe ? `${s.exe} — ${s.title}` : '–'}</dd>
        <dt>Config</dt>
        <dd title={s.config_path}>{s.config_path}</dd>
      </dl>
      {#if s.config_error}
        <p class="error">Config error, the last good config stays in use:<br />{s.config_error}</p>
      {/if}
    {:else}
      <p class="muted">Starting…</p>
    {/if}
  </section>

  <section class="panel">
    <h2>Switch profile</h2>
    {#if s}
      <div class="switch">
        <button class:on={!s.manual} onclick={() => api.setProfile(null)}>Automatic</button>
        {#each s.profiles as p}
          <button class:on={s.manual && s.profile === p} onclick={() => api.setProfile(p)}>{p}</button>
        {/each}
      </div>
      <p class="muted hint">
        On the pad: hold the encoder and turn it to preview profiles (the LEDs blink), release to switch. Landing on
        the profile the rules would pick means automatic.
      </p>
    {/if}
  </section>

  <section class="panel log">
    <h2>Activity</h2>
    <ol>
      {#each app.log as entry}
        <li><span class="muted">{entry.time}</span> {entry.text}</li>
      {:else}
        <li class="muted">Press something on the pad.</li>
      {/each}
    </ol>
  </section>
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }
  .log {
    grid-column: 1 / -1;
  }
  .current {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-bottom: 12px;
  }
  .big-swatch {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid rgb(0 0 0 / 0.15);
    flex: none;
  }
  .name {
    font-size: 18px;
    font-weight: 600;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px 12px;
    margin: 0;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .switch {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .switch button.on {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-fg);
  }
  .hint {
    margin: 10px 0 0;
    font-size: 13px;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    font-family: Consolas, 'Cascadia Mono', monospace;
    font-size: 12px;
    max-height: 300px;
    overflow: auto;
  }
  li {
    padding: 2px 0;
  }
</style>
