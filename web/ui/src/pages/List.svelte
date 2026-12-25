<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import Plus from '@lucide/svelte/icons/plus'
  import Glyph from '../components/Glyph.svelte'
  import TaskLine from '../components/TaskLine.svelte'
  import { app } from '../lib/app.svelte'
  import { prefs, toggleFold } from '../lib/prefs.svelte'
  import { ui } from '../lib/ui.svelte'
</script>

<div class="scroll list">
  {#each app.visibleLanes as lane (lane.id)}
    {const tasks = $derived(app.tasksByLane.get(lane.id) ?? [])}
    {const fold = $derived(`list:${lane.id}`)}
    <section>
      <div class="head row">
        <button class="row grow" aria-expanded={!prefs.folded[fold]} onclick={() => toggleFold(fold)}>
          {#if prefs.folded[fold]}<ChevronRight size={14} />{:else}<ChevronDown size={14} />{/if}
          <Glyph status={lane.status} size={15} /><h2>{lane.name}</h2><span class="count">{tasks.length}</span>
        </button>
        <button class="icon" aria-label="Add to {lane.name}" onclick={() => ui.open({ kind: 'task', laneId: lane.id })}><Plus size={15} /></button>
      </div>
      {#if !prefs.folded[fold]}{#each tasks as task (task.id)}<TaskLine {task} />{/each}{/if}
    </section>
  {/each}
</div>

<style>
  .list { padding: 10px 14px 40px; }
  section { margin-bottom: 12px; }
  .head { position: sticky; top: -10px; z-index: 1; padding: 5px 8px; border-radius: 8px; background: var(--lane); }
</style>
