<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- Editor for one control's actions, run in order. -->
<script lang="ts">
  import ChordInput from './ChordInput.svelte'
  import { ACTION_KINDS, ACTION_NAMES, newAction, type ActionKind, type EditAction } from './config'

  let {
    actions = $bindable(),
    profiles,
    hasRelease,
  }: { actions: EditAction[]; profiles: string[]; hasRelease: boolean } = $props()

  function setKind(i: number, kind: ActionKind) {
    actions[i] = kind === 'profile' ? { ...newAction(kind), value: profiles[0] ?? '' } : newAction(kind)
  }

  function move(i: number, by: number) {
    const j = i + by
    ;[actions[i], actions[j]] = [actions[j], actions[i]]
  }
</script>

<ol>
  {#each actions as action, i (i)}
    <li>
      <select value={action.kind} onchange={(e) => setKind(i, e.currentTarget.value as ActionKind)}>
        {#each ACTION_KINDS as kind}
          <option value={kind}>{ACTION_NAMES[kind]}</option>
        {/each}
      </select>

      <div class="value">
        {#if action.kind === 'keys' || action.kind === 'hold'}
          <ChordInput bind:value={action.value} />
          {#if action.kind === 'hold' && !hasRelease}
            <span class="muted note">this control has no release, so it taps</span>
          {/if}
        {:else if action.kind === 'text'}
          <textarea bind:value={action.value} rows="2" placeholder="Text to type"></textarea>
        {:else if action.kind === 'click'}
          <select bind:value={action.value}>
            <option value="left">Left</option>
            <option value="right">Right</option>
            <option value="middle">Middle</option>
          </select>
        {:else if action.kind === 'scroll' || action.kind === 'hscroll'}
          <input
            type="number"
            value={action.value}
            oninput={(e) => (action.value = e.currentTarget.value)}
            class="num"
          />
          <span class="muted note">notches, positive is {action.kind === 'scroll' ? 'up' : 'right'}</span>
        {:else if action.kind === 'run'}
          <input bind:value={action.value} placeholder="notepad.exe or a path, %VARS% allowed" class="wide" />
          <input bind:value={action.args} placeholder="arguments" class="wide" />
        {:else if action.kind === 'open'}
          <input
            bind:value={action.value}
            placeholder="https://…, a file or folder, or shell:AppsFolder\AppID for Store apps"
            class="wide"
          />
        {:else if action.kind === 'shell'}
          <input bind:value={action.value} placeholder="cmd /C command line" class="wide mono" />
        {:else if action.kind === 'profile'}
          <select bind:value={action.value}>
            {#each profiles as p}
              <option value={p}>{p}</option>
            {/each}
          </select>
        {/if}
      </div>

      <div class="tools">
        <button class="icon" title="Move up" disabled={i === 0} onclick={() => move(i, -1)}>↑</button>
        <button class="icon" title="Move down" disabled={i === actions.length - 1} onclick={() => move(i, 1)}>↓</button>
        <button class="icon danger" title="Remove" onclick={() => actions.splice(i, 1)}>✕</button>
      </div>
    </li>
  {/each}
</ol>
<button onclick={() => actions.push(newAction())}>+ Add action</button>
{#if actions.length > 1}
  <span class="muted note">Actions run top to bottom.</span>
{/if}

<style>
  ol {
    list-style: none;
    margin: 0 0 8px;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  li {
    display: grid;
    grid-template-columns: 180px 1fr auto;
    gap: 8px;
    align-items: start;
  }
  .value {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .tools {
    display: flex;
    gap: 4px;
  }
  textarea,
  .wide {
    width: 100%;
  }
  .num {
    width: 80px;
  }
  .mono {
    font-family: Consolas, 'Cascadia Mono', monospace;
  }
  .note {
    font-size: 12px;
  }
</style>
