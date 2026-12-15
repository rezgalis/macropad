<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import ActionList from './ActionList.svelte'
  import PadDiagram from './PadDiagram.svelte'
  import { CONTROL_NAMES, isKey, newProfile, removeProfile, renameProfile, type ControlKey } from './config'
  import { app } from './state.svelte'

  const config = $derived(app.draft!)
  let index = $state(0)
  let control = $state<ControlKey>('button1')
  let confirmDelete = $state(false)
  let nameBeforeEdit = ''

  const names = $derived(config.profiles.map((p) => p.name))
  const profile = $derived(config.profiles[Math.min(index, config.profiles.length - 1)])
  const duplicate = $derived(names.filter((n) => n === profile.name).length > 1)
  const ruleCount = $derived(config.rules.filter((r) => r.profile === profile.name).length)
  const isDefault = $derived(config.defaultProfile === profile.name)

  function select(i: number) {
    index = i
    confirmDelete = false
  }

  function add() {
    let n = 1
    while (names.includes(`Profile ${n}`)) n++
    config.profiles.push(newProfile(`Profile ${n}`))
    select(config.profiles.length - 1)
  }

  function move(by: number) {
    const j = index + by
    ;[config.profiles[index], config.profiles[j]] = [config.profiles[j], config.profiles[index]]
    index = j
  }

  function remove() {
    if (!confirmDelete) {
      confirmDelete = true
      return
    }
    removeProfile(config, profile.name)
    select(Math.max(0, index - 1))
  }
</script>

<div class="layout">
  <aside class="panel">
    <h2>Profiles</h2>
    <ul>
      {#each config.profiles as p, i}
        <li>
          <button class:active={i === index} onclick={() => select(i)}>
            <span class="swatch" style:background={p.colour}></span>
            <span class="pname">{p.name}</span>
            {#if p.name === config.defaultProfile}<span class="muted tag">default</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
    <div class="row">
      <button onclick={add}>+ New</button>
      <button class="icon" title="Move up" disabled={index === 0} onclick={() => move(-1)}>↑</button>
      <button class="icon" title="Move down" disabled={index === config.profiles.length - 1} onclick={() => move(1)}>
        ↓
      </button>
    </div>
    <p class="muted hint">The order is the order the encoder steps through when switching.</p>
  </aside>

  <section class="editor">
    <div class="panel">
      <div class="row head">
        <label>
          Name
          <input
            bind:value={profile.name}
            onfocus={() => (nameBeforeEdit = profile.name)}
            onchange={() => renameProfile(config, nameBeforeEdit, profile.name)}
          />
        </label>
        <label>
          Colour
          <input type="color" bind:value={profile.colour} oninput={() => app.preview(profile.colour)} />
        </label>
        <label>
          LEDs
          <select bind:value={profile.effect}>
            <option value="solid">Solid</option>
            <option value="blink">Blink</option>
            <option value="pulse">Pulse</option>
          </select>
        </label>
        <span class="spacer"></span>
        {#if isDefault}
          <span class="muted" title="Used when no rule matches">Default profile</span>
        {:else}
          <button onclick={() => (config.defaultProfile = profile.name)} title="Use when no rule matches">
            Make default
          </button>
          <button class="danger" onclick={remove} onblur={() => (confirmDelete = false)}>
            {confirmDelete ? (ruleCount ? `Delete with ${ruleCount} rule(s)?` : 'Really delete?') : 'Delete'}
          </button>
        {/if}
      </div>
      {#if duplicate}<p class="error">Another profile has this name.</p>{/if}
    </div>

    <div class="panel">
      <PadDiagram {profile} bind:selected={control} />
    </div>

    <div class="panel">
      <h2>{CONTROL_NAMES[control]}</h2>
      {#if control === 'encoder_press'}
        <p class="muted hint">Runs on a click without turning. Holding the encoder and turning switches profiles.</p>
      {/if}
      <ActionList
        bind:actions={profile.controls[control]}
        profiles={names}
        hasRelease={isKey(control)}
      />
    </div>
  </section>
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: 220px 1fr;
    gap: 14px;
    align-items: start;
  }
  ul {
    list-style: none;
    margin: 0 0 10px;
    padding: 0;
  }
  li button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    border-color: transparent;
    background: transparent;
    text-align: left;
  }
  li button.active {
    background: var(--hover);
    font-weight: 600;
  }
  .pname {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tag {
    font-size: 11px;
    font-weight: normal;
  }
  .hint {
    font-size: 12px;
    margin: 8px 0 0;
  }
  .editor {
    display: grid;
    gap: 14px;
    min-width: 0;
  }
  .head label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .spacer {
    flex: 1;
  }
</style>
