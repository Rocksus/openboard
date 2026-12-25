<!-- Over the board: layout, filters, display settings, and Add. -->
<script lang="ts">
  import Columns from '@lucide/svelte/icons/columns-3'
  import Funnel from '@lucide/svelte/icons/list-filter'
  import Rows from '@lucide/svelte/icons/rows-3'
  import Sliders from '@lucide/svelte/icons/sliders-horizontal'
  import X from '@lucide/svelte/icons/x'
  import { app } from '../lib/app.svelte'
  import { isFiltering, noFilter, type Swimlanes } from '../lib/board'
  import { setBoard, type BoardPrefs } from '../lib/prefs.svelte'
  import { KIND_TITLE, KINDS, PRIORITIES, PRIORITY_TITLE } from '../lib/types'
  import { LINE, ui, type MenuItem } from '../lib/ui.svelte'

  const count = $derived(app.visibleLanes.reduce((sum, lane) => sum + (app.tasksByLane.get(lane.id)?.length ?? 0), 0))
  const filtering = $derived(isFiltering(app.filter))
  const module = $derived(app.modules.find((module) => module.id === app.filter.module))
  const set = (change: Partial<BoardPrefs>) => app.projectId && setBoard(app.projectId, change)

  const flip = <T,>(list: T[], value: T) => (list.includes(value) ? list.filter((other) => other !== value) : [...list, value])

  const filters = (): MenuItem[] => {
    const f = app.filter
    return [
      {
        title: 'Type',
        children: () => KINDS.map((kind) => ({ title: KIND_TITLE[kind], checked: f.kinds.includes(kind), keep: true, run: () => (f.kinds = flip(f.kinds, kind)) })),
      },
      {
        title: 'Priority',
        children: () =>
          PRIORITIES.map((p) => ({ title: PRIORITY_TITLE[p], checked: f.priorities.includes(p), keep: true, run: () => (f.priorities = flip(f.priorities, p)) })),
      },
      {
        title: 'Labels',
        disabled: app.labels.length === 0,
        children: () =>
          app.labels.map((l) => ({ title: l.name, dot: l.color, checked: f.labels.includes(l.id), keep: true, run: () => (f.labels = flip(f.labels, l.id)) })),
      },
      {
        title: 'Module',
        disabled: app.modules.length === 0,
        children: () =>
          app.modules.map((m) => ({ title: m.name, checked: f.module === m.id, keep: true, run: () => (f.module = f.module === m.id ? null : m.id) })),
      },
      LINE,
      { title: 'Clear filters', disabled: !filtering, run: () => (app.filter = noFilter()) },
    ]
  }

  const ROWS: [Swimlanes, string][] = [['none', 'None'], ['module', 'Module'], ['priority', 'Priority'], ['label', 'Label']]
  const DAYS: [number, string][] = [[7, 'Last 7 days'], [30, 'Last 30 days'], [0, 'All']]
  const FIELDS: [keyof BoardPrefs['fields'], string][] = [
    ['id', 'Type and ID'], ['priority', 'Priority'], ['due', 'Due date'], ['labels', 'Labels'], ['module', 'Module'],
  ]
  const display = (): MenuItem[] => {
    const b = app.board
    return [
      { title: 'Swimlanes', children: () => ROWS.map(([value, title]) => ({ title, checked: app.board.swimlanes === value, run: () => set({ swimlanes: value }) })) },
      { title: 'Finished items', children: () => DAYS.map(([value, title]) => ({ title, checked: app.board.doneDays === value, run: () => set({ doneDays: value }) })) },
      {
        title: 'Card fields',
        children: () =>
          FIELDS.map(([field, title]) => ({
            title,
            checked: app.board.fields[field],
            keep: true,
            run: () => set({ fields: { ...app.board.fields, [field]: !app.board.fields[field] } }),
          })),
      },
      LINE,
      { title: 'Show backlog', checked: b.backlog, keep: true, run: () => set({ backlog: !app.board.backlog }) },
      { title: 'Compact cards', checked: b.compact, keep: true, run: () => set({ compact: !app.board.compact }) },
    ]
  }
</script>

<div class="bar-row">
  <h2>Work items</h2>
  <span class="count">{count}</span>
  {#if module}
    <button class="button on" onclick={() => (app.filter.module = null)} aria-label="Stop showing only {module.name}"><span class="cut">{module.name}</span><X size={13} /></button>
  {/if}
  <span class="grow"></span>
  <button class="button wide" onclick={() => set({ layout: app.board.layout === 'board' ? 'list' : 'board' })} title="Switch between Kanban and List">
    {#if app.board.layout === 'board'}<Columns size={14} />Kanban{:else}<Rows size={14} />List{/if}
  </button>
  <button class={['icon', { on: filtering }]} aria-label="Filters" title="Filters" aria-haspopup="menu" onclick={(event) => ui.openMenu(event, filters, 'Filters')}><Funnel size={16} /></button>
  <button class="icon" aria-label="Display" title="Display" aria-haspopup="menu" onclick={(event) => ui.openMenu(event, display, 'Display')}><Sliders size={16} /></button>
  <button class="button primary" onclick={() => ui.open({ kind: 'task' })}><span class="long">Add work item</span><span class="short">Add</span></button>
</div>

<style>
  .bar-row { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 9px 18px; border-bottom: 1px solid var(--border); }
  .short { display: none; }
  @media (max-width: 640px) {
    .bar-row { padding: 8px 12px; }
    .long { display: none; }
    .short { display: inline; }
  }
</style>
