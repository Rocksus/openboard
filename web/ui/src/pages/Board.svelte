<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import Plus from '@lucide/svelte/icons/plus'
  import { tick } from 'svelte'
  import Card from '../components/Card.svelte'
  import Cell from '../components/Cell.svelte'
  import Glyph from '../components/Glyph.svelte'
  import LaneHead from '../components/LaneHead.svelte'
  import { app } from '../lib/app.svelte'
  import { inRow, isFiltering } from '../lib/board'
  import { drag } from '../lib/drag.svelte'
  import { prefs, toggleFold } from '../lib/prefs.svelte'
  import type { Lane } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  /** The lane with the open "new task" field. */
  let adding = $state<string | null>(null)
  let title = $state('')
  let field = $state<HTMLInputElement>()

  const empty = $derived(isFiltering(app.filter) ? 'No matching work items' : 'Drop work items here')
  const tasksIn = (lane: Lane) => app.tasksByLane.get(lane.id) ?? []

  async function open(lane: Lane) {
    if (prefs.folded[lane.id]) toggleFold(lane.id)
    adding = lane.id
    title = ''
    await tick()
    field?.focus()
  }

  async function add(lane: Lane) {
    const text = title.trim()
    if (!text) {
      adding = null
      return
    }
    title = ''
    // Kept open for the next one; a refused title comes back.
    if (!(await app.addTask(lane, text)) && !title) title = text
  }
</script>

{#snippet adder(lane: Lane)}
  {#if adding === lane.id}
    <form onsubmit={(event) => (event.preventDefault(), void add(lane))}>
      <input
        class="field" placeholder="Title, then Return" aria-label="New work item in {lane.name}" bind:value={title} bind:this={field}
        onkeydown={(event) => event.key === 'Escape' && (event.stopPropagation(), (adding = null))}
        onblur={() => !title.trim() && (adding = null)}
      />
    </form>
  {:else}
    <button class="new dim" onclick={() => open(lane)}><Plus size={14} />New task</button>
  {/if}
{/snippet}

{#if app.rows.length > 0}
  <div class="swim scroll" data-scroll-x data-scroll-y>
    <div class="grid" style:--n={app.visibleLanes.length}>
      <div class="heads">
        {#each app.visibleLanes as lane (lane.id)}
          <LaneHead {lane} count={tasksIn(lane).length} add={() => ui.open({ kind: 'task', laneId: lane.id })} />
        {/each}
      </div>
      {#each app.rows as row (row.key)}
        {const fold = $derived(`row:${app.projectId}:${row.key}`)}
        {const count = $derived(app.visibleLanes.reduce((sum, lane) => sum + tasksIn(lane).filter((task) => inRow(task, row.row)).length, 0))}
        <button class="rowhead" aria-expanded={!prefs.folded[fold]} onclick={() => toggleFold(fold)}>
          {#if prefs.folded[fold]}<ChevronRight size={14} />{:else}<ChevronDown size={14} />{/if}
          {#if row.row.by === 'priority'}<Glyph priority={row.row.priority} size={14} />{:else if row.color}<Glyph dot={row.color} />{/if}
          <strong>{row.title}</strong><span class="count">{count}</span>
        </button>
        {#if !prefs.folded[fold]}
          <div class="cells">
            {#each app.visibleLanes as lane (lane.id)}
              <div class="cell" data-cell={lane.id} data-row={row.key}>
                <Cell laneId={lane.id} {row} tasks={tasksIn(lane).filter((task) => inRow(task, row.row))} empty="" />
              </div>
            {/each}
          </div>
        {/if}
      {/each}
    </div>
  </div>
{:else}
  <div class="board" data-scroll-x>
    {#each app.visibleLanes as lane (lane.id)}
      {const tasks = $derived(tasksIn(lane))}
      {#if prefs.folded[lane.id]}
        <button class={['lane strip', { over: drag.target?.laneId === lane.id }]} data-cell={lane.id} aria-label="Unfold {lane.name}" title="Unfold {lane.name}" onclick={() => toggleFold(lane.id)}>
          <Glyph status={lane.status} size={15} /><span class="count">{tasks.length}</span><span class="side">{lane.name}</span>
        </button>
      {:else}
        <section class={['lane', { over: drag.target?.laneId === lane.id }]} aria-label={lane.name} data-cell={lane.id}>
          <LaneHead {lane} count={tasks.length} add={() => open(lane)} />
          {#if prefs.newAtTop && adding === lane.id}<div class="top">{@render adder(lane)}</div>{/if}
          <div class="cards" data-scroll-y>
            <Cell laneId={lane.id} {tasks} {empty} />
            {#if !(prefs.newAtTop && adding === lane.id)}{@render adder(lane)}{/if}
          </div>
        </section>
      {/if}
    {/each}
    <button class="addlane dim" onclick={() => app.addLane()}><Plus size={14} />Add lane</button>
  </div>
{/if}

{#if drag.task}
  <div class="float" style:left="{drag.x}px" style:top="{drag.y}px" style:width="{drag.width}px"><Card task={drag.task} lifted /></div>
{/if}

<style>
  .board { flex: 1; min-height: 0; display: flex; gap: 12px; padding: 14px; overflow: auto hidden; scroll-snap-type: x proximity; }
  .lane { flex: 1 0 264px; max-width: 340px; display: flex; flex-direction: column; min-height: 0; padding: 7px 7px 0; border-radius: 12px; background: var(--lane); scroll-snap-align: center; }
  .over { background: color-mix(in srgb, var(--accent) 10%, var(--lane)); }
  .strip { flex: 0 0 40px; align-items: center; gap: 9px; padding: 12px 0; }
  .side { writing-mode: vertical-rl; font-weight: 650; }
  .cards { flex: 1; min-height: 0; overflow: auto; padding: 1px 2px 8px; margin: 0 -2px; }
  .top { padding: 0 0 8px; }
  .new { display: flex; align-items: center; gap: 7px; width: 100%; padding: 7px 8px; border-radius: 8px; font-weight: 500; }
  .new:hover, .addlane:hover { background: var(--faint); }
  .addlane { display: flex; align-items: center; gap: 6px; align-self: flex-start; flex: none; padding: 9px 14px; border-radius: 10px; white-space: nowrap; font-weight: 500; }
  .swim { padding: 0 14px 14px; }
  .grid { display: grid; gap: 6px; width: max-content; min-width: 100%; }
  .heads, .cells { display: grid; grid-template-columns: repeat(var(--n), minmax(256px, 1fr)); gap: 12px; }
  .heads { position: sticky; top: 0; z-index: 2; padding-top: 12px; background: var(--page-flat); }
  .rowhead { position: sticky; left: 0; display: flex; align-items: center; gap: 7px; width: max-content; padding: 6px 8px; border-radius: 7px; }
  .rowhead:hover { background: var(--faint); }
  .cell { min-height: 52px; padding: 8px 8px 1px; border-radius: 11px; background: var(--lane); }
  .float { position: fixed; z-index: 80; pointer-events: none; }
</style>
