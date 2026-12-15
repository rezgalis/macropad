<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import { api, type AppWindow } from './api'
  import { DAYS, newRule } from './config'
  import { app } from './state.svelte'

  const config = $derived(app.draft!)
  const names = $derived(config.profiles.map((p) => p.name))

  let pickerFor = $state<number | null>(null)
  let windows = $state<AppWindow[]>([])
  let newExe = $state<string[]>([])

  /** Index of the rule the engine is using right now; only meaningful while the draft matches the saved file. */
  const activeRule = $derived.by(() => {
    const m = /^rule (\d+) /.exec(app.status?.reason ?? '')
    return m && !app.dirty && !app.status?.manual ? Number(m[1]) - 1 : -1
  })

  async function openPicker(i: number) {
    if (pickerFor === i) {
      pickerFor = null
      return
    }
    windows = await api.runningApps()
    pickerFor = i
  }

  function addExe(i: number, exe: string) {
    const rule = config.rules[i]
    const e = exe.trim()
    if (e && !rule.exe.some((x) => x.toLowerCase() === e.toLowerCase())) rule.exe.push(e)
  }

  function escapeRegex(s: string) {
    return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  }

  function toggleDay(i: number, day: string) {
    const days = config.rules[i].days
    const at = days.indexOf(day)
    if (at >= 0) days.splice(at, 1)
    else days.push(day)
  }

  function move(i: number, by: number) {
    const j = i + by
    ;[config.rules[i], config.rules[j]] = [config.rules[j], config.rules[i]]
  }
</script>

<p class="muted intro">
  Rules are checked top to bottom; the first one that matches picks the profile. If none match,
  <strong>{config.defaultProfile}</strong> is used. Every condition you fill in has to match; empty ones match anything.
</p>

<ol>
  {#each config.rules as rule, i}
    <li class="panel" class:active={i === activeRule}>
      <div class="row head">
        <span class="num">{i + 1}</span>
        <select bind:value={rule.profile}>
          {#each names as n}
            <option value={n}>{n}</option>
          {/each}
          {#if !names.includes(rule.profile)}<option value={rule.profile}>{rule.profile} (missing)</option>{/if}
        </select>
        {#if i === activeRule}<span class="badge">active now</span>{/if}
        <span class="spacer"></span>
        <button class="icon" title="Move up" disabled={i === 0} onclick={() => move(i, -1)}>↑</button>
        <button class="icon" title="Move down" disabled={i === config.rules.length - 1} onclick={() => move(i, 1)}>↓</button>
        <button class="icon danger" title="Delete rule" onclick={() => config.rules.splice(i, 1)}>✕</button>
      </div>

      <div class="fields">
        <span class="label">Apps</span>
        <div class="row">
          {#each rule.exe as exe, j}
            <span class="chip">{exe}<button class="x" title="Remove" onclick={() => rule.exe.splice(j, 1)}>✕</button></span>
          {/each}
          <input
            class="exe-input"
            placeholder="app.exe"
            bind:value={newExe[i]}
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                addExe(i, newExe[i] ?? '')
                newExe[i] = ''
              }
            }}
            onblur={() => {
              addExe(i, newExe[i] ?? '')
              newExe[i] = ''
            }}
          />
          <button onclick={() => openPicker(i)}>{pickerFor === i ? 'Close' : 'Pick from open windows'}</button>
        </div>

        {#if pickerFor === i}
          <span></span>
          <ul class="picker">
            {#each windows as w}
              <li>
                <span class="w-exe">{w.exe}</span>
                <span class="w-title muted" title={w.title}>{w.title}</span>
                <button onclick={() => addExe(i, w.exe)}>+ app</button>
                <button onclick={() => (rule.title = escapeRegex(w.title))} title="Match this exact title">
                  + title
                </button>
              </li>
            {/each}
          </ul>
        {/if}

        <span class="label">Title</span>
        <input class="mono" bind:value={rule.title} placeholder="regex, e.g. meeting|call (case-insensitive)" />

        <span class="label">Time</span>
        <div class="row">
          <input type="time" bind:value={rule.timeFrom} />
          <span class="muted">to</span>
          <input type="time" bind:value={rule.timeTo} />
          {#if rule.timeFrom || rule.timeTo}
            <button class="icon" title="Any time" onclick={() => (rule.timeFrom = rule.timeTo = '')}>✕</button>
          {/if}
          {#if (rule.timeFrom && !rule.timeTo) || (!rule.timeFrom && rule.timeTo)}
            <span class="error">set both times</span>
          {/if}
        </div>

        <span class="label">Days</span>
        <div class="row">
          {#each DAYS as day}
            <button class="day" class:on={rule.days.includes(day)} onclick={() => toggleDay(i, day)}>{day}</button>
          {/each}
          {#if !rule.days.length}<span class="muted">any day</span>{/if}
        </div>
      </div>
    </li>
  {/each}
</ol>

<button onclick={() => config.rules.push(newRule(names[0] ?? ''))}>+ Add rule</button>

<style>
  .intro {
    margin: 0 0 12px;
  }
  ol {
    list-style: none;
    margin: 0 0 12px;
    padding: 0;
    display: grid;
    gap: 10px;
  }
  li.active {
    border-color: var(--accent);
  }
  .head {
    margin-bottom: 10px;
  }
  .num {
    font-weight: 600;
    color: var(--muted);
    width: 18px;
  }
  .badge {
    font-size: 12px;
    color: var(--accent);
  }
  .spacer {
    flex: 1;
  }
  .fields {
    display: grid;
    grid-template-columns: 60px 1fr;
    gap: 8px 10px;
    align-items: center;
  }
  .label {
    color: var(--muted);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px 4px 2px 8px;
    border-radius: 12px;
    background: var(--hover);
  }
  .chip .x {
    border: none;
    background: transparent;
    padding: 0 4px;
    font-size: 11px;
  }
  .exe-input {
    width: 140px;
  }
  .mono {
    font-family: Consolas, 'Cascadia Mono', monospace;
  }
  .picker {
    list-style: none;
    margin: 0;
    padding: 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    max-height: 220px;
    overflow: auto;
    display: grid;
    gap: 4px;
  }
  .picker li {
    display: grid;
    grid-template-columns: 160px 1fr auto auto;
    gap: 8px;
    align-items: center;
  }
  .w-exe {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .w-title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .day {
    width: 46px;
    padding: 4px 0;
  }
  .day.on {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-fg);
  }
</style>
