<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- The pad as a picture: click a key or a part of the encoder to edit it. -->
<script lang="ts">
  import { describeBinding, KEY_CONTROLS, type ControlKey, type EditProfile } from './config'
  import { app } from './state.svelte'

  let { profile, selected = $bindable() }: { profile: EditProfile; selected: ControlKey } = $props()

  // As many keys as the pad has; all of them until a pad has said how many it has.
  const KEYS = $derived(KEY_CONTROLS.slice(0, app.keys ?? KEY_CONTROLS.length))
</script>

<div class="pad">
  <div class="keys">
    {#each KEYS as key, i}
      <button
        class="key"
        class:selected={selected === key}
        style:--glow={profile.colour}
        onclick={() => (selected = key)}
      >
        <span class="led"></span>
        <span class="label">{i + 1}</span>
        <span class="binding">{describeBinding(profile.controls[key])}</span>
      </button>
    {/each}
  </div>

  <div class="encoder">
    <button class="turn" class:selected={selected === 'encoder_ccw'} onclick={() => (selected = 'encoder_ccw')}>
      <span class="arrow">↺</span>
      <span class="binding">{describeBinding(profile.controls.encoder_ccw)}</span>
    </button>
    <button class="knob" class:selected={selected === 'encoder_press'} onclick={() => (selected = 'encoder_press')}>
      <span class="binding">{describeBinding(profile.controls.encoder_press)}</span>
    </button>
    <button class="turn" class:selected={selected === 'encoder_cw'} onclick={() => (selected = 'encoder_cw')}>
      <span class="arrow">↻</span>
      <span class="binding">{describeBinding(profile.controls.encoder_cw)}</span>
    </button>
  </div>
</div>

<style>
  .pad {
    display: flex;
    gap: 22px;
    align-items: center;
    padding: 16px;
    border-radius: 14px;
    background: #2a2a2e;
    width: fit-content;
  }
  button {
    color: #e8e8ea;
    border: 2px solid transparent;
  }
  button.selected {
    border-color: var(--accent);
  }
  .keys {
    display: grid;
    grid-template-columns: repeat(3, 96px);
    gap: 10px;
  }
  .key {
    position: relative;
    width: 96px;
    height: 96px;
    border-radius: 10px;
    background: #3b3b40;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    padding: 8px;
    text-align: left;
  }
  .key:hover:not(.selected) {
    background: #45454b;
  }
  .led {
    position: absolute;
    top: 8px;
    left: 50%;
    translate: -50% 0;
    width: 22px;
    height: 6px;
    border-radius: 3px;
    background: var(--glow);
    box-shadow: 0 0 10px 2px var(--glow);
  }
  .label {
    font-size: 11px;
    opacity: 0.6;
  }
  .binding {
    font-size: 12px;
    line-height: 1.25;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    word-break: break-word;
  }
  .encoder {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .knob {
    width: 96px;
    height: 96px;
    border-radius: 50%;
    background: radial-gradient(circle at 40% 35%, #5a5a60, #303034);
    display: flex;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: 12px;
  }
  .knob:hover:not(.selected) {
    background: radial-gradient(circle at 40% 35%, #66666d, #38383c);
  }
  .turn {
    width: 78px;
    min-height: 64px;
    background: #3b3b40;
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    text-align: center;
    padding: 6px;
  }
  .turn:hover:not(.selected) {
    background: #45454b;
  }
  .arrow {
    font-size: 18px;
  }
</style>
