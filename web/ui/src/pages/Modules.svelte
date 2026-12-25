<script lang="ts">
  import Box from '@lucide/svelte/icons/box'
  import Ellipsis from '@lucide/svelte/icons/ellipsis'
  import Bar from '../components/Bar.svelte'
  import { app } from '../lib/app.svelte'
  import { percent } from '../lib/board'
  import { moduleMenu } from '../lib/menus'
  import type { Module } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  const archived = $derived(app.allModules.filter((module) => module.archived))
</script>

{#snippet card(module: Module)}
  {const tasks = $derived(app.tasks.filter((task) => task.module_id === module.id))}
  {const done = $derived(tasks.filter((task) => task.status === 'done').length)}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class={['tile card', { old: module.archived }]} oncontextmenu={(event) => ui.openMenu(event, moduleMenu(module))}>
    <div class="row">
      <Box size={16} />
      <button class="grow cut" disabled={module.archived} onclick={() => app.show({ module: module.id })}><h2 class="cut">{module.name}</h2></button>
      <button class="icon" aria-label="{module.name} menu" aria-haspopup="menu" onclick={(event) => ui.openMenu(event, moduleMenu(module))}><Ellipsis size={15} /></button>
    </div>
    {#if module.description}<p class="dim text">{module.description}</p>{/if}
    <Bar {done} total={tasks.length} />
    <span class="row dim small"><span class="grow">{done} of {tasks.length} done</span>{percent(done, tasks.length)}%</span>
  </div>
{/snippet}

<div class="scroll pad">
  <div class="row"><h2>Modules</h2><span class="count">{app.modules.length}</span><span class="grow"></span>
    <button class="button primary" onclick={() => ui.open({ kind: 'module', module: null })}>New module</button></div>
  {#if app.modules.length === 0}
    <div class="empty"><Box size={34} opacity={0.4} /><h2>No modules</h2><p class="dim">A module groups work items that belong together, like an epic.</p></div>
  {/if}
  <div class="grid">{#each app.modules as module (module.id)}{@render card(module)}{/each}</div>
  {#if archived.length > 0}
    <h2 class="dim">Archived</h2>
    <div class="grid">{#each archived as module (module.id)}{@render card(module)}{/each}</div>
  {/if}
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 270px), 1fr)); gap: 14px; }
  .card { display: grid; gap: 10px; align-content: start; }
  .card button:disabled { opacity: 1; }
  .old { opacity: 0.65; }
  .text { white-space: pre-line; }
</style>
