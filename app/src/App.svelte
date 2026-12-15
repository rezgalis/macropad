<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { app } from './lib/state.svelte'
  import StatusTab from './lib/StatusTab.svelte'
  import ProfilesTab from './lib/ProfilesTab.svelte'
  import RulesTab from './lib/RulesTab.svelte'
  import SettingsTab from './lib/SettingsTab.svelte'
  import { api } from './lib/api'

  const TABS = ['Status', 'Profiles', 'Rules', 'Settings'] as const
  let tab = $state<(typeof TABS)[number]>('Status')

  onMount(() => {
    void app.init()
    // Ctrl+S saves from any tab.
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === 's' && app.dirty && !app.recordingChord) {
        e.preventDefault()
        // Commit the field being edited first (e.g. a profile rename updates references on change).
        ;(document.activeElement as HTMLElement | null)?.blur()
        void app.save()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  })
</script>

<header>
  <nav>
    {#each TABS as t}
      <button class:active={tab === t} onclick={() => (tab = t)}>{t}</button>
    {/each}
  </nav>
  <div class="pad" title={app.firmware ? `firmware ${app.firmware}` : ''}>
    <span class="dot" class:on={app.firmware}></span>
    {app.firmware ? 'Pad connected' : 'Pad not connected'}
  </div>
</header>

{#if app.dirty || app.saveError}
  <div class="savebar">
    {#if app.saveError}
      <span class="error">{app.saveError}</span>
    {:else}
      <span>Unsaved changes</span>
    {/if}
    <span class="spacer"></span>
    <button onclick={() => app.discard()}>Discard</button>
    <button class="primary" disabled={!app.dirty || app.saving} onclick={() => app.save()}>
      {app.saving ? 'Saving…' : 'Save'}
    </button>
  </div>
{/if}

<main>
  {#if tab === 'Status'}
    <StatusTab />
  {:else if app.loadError}
    <div class="panel">
      <p class="error">{app.loadError}</p>
      <p class="muted">Fix the file, then reload. The pad keeps using the last good config meanwhile.</p>
      <div class="row">
        <button onclick={() => api.editConfigFile()}>Open in Notepad</button>
        <button onclick={() => app.load()}>Reload</button>
      </div>
    </div>
  {:else if !app.draft}
    <p class="muted">Loading…</p>
  {:else if tab === 'Profiles'}
    <ProfilesTab />
  {:else if tab === 'Rules'}
    <RulesTab />
  {:else}
    <SettingsTab />
  {/if}
</main>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 14px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
    position: sticky;
    top: 0;
    z-index: 2;
  }
  nav {
    display: flex;
    gap: 4px;
    flex: 1;
  }
  nav button {
    border-color: transparent;
    background: transparent;
  }
  nav button.active {
    background: var(--hover);
    font-weight: 600;
  }
  .pad {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muted);
  }
  .dot.on {
    background: #22a35a;
  }
  .savebar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 14px;
    background: var(--warn-bg);
    border-bottom: 1px solid var(--line);
    position: sticky;
    top: 47px;
    z-index: 1;
  }
  .spacer {
    flex: 1;
  }
  main {
    padding: 14px;
  }
</style>
