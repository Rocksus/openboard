<!-- A work item's properties, as the display settings want them. -->
<script lang="ts">
  import Ban from '@lucide/svelte/icons/ban'
  import Bot from '@lucide/svelte/icons/bot'
  import Box from '@lucide/svelte/icons/box'
  import Calendar from '@lucide/svelte/icons/calendar'
  import { app } from '../lib/app.svelte'
  import { dueText } from '../lib/dates'
  import { holds } from '../lib/menus'
  import { PRIORITY_TITLE, type Task } from '../lib/types'
  import Glyph from './Glyph.svelte'

  let { task }: { task: Task } = $props()
  // Labels and modules are the open project's; Home shows other projects' items without them.
  const own = $derived(task.project_id === app.loadedProject)
  const fields = $derived(app.board.fields)
  const labels = $derived(own && fields.labels ? app.labels.filter((label) => task.label_ids.includes(label.id)) : [])
  const module = $derived(own && fields.module ? app.allModules.find((module) => module.id === task.module_id) : undefined)
</script>

{#if fields.priority && task.priority !== 'none'}
  <span class="chip" title={PRIORITY_TITLE[task.priority]}><Glyph priority={task.priority} size={14} faded={task.status === 'done'} /></span>
{/if}
{#if labels.length > 2}
  <span class="chip more" title={labels.map((label) => label.name).join(', ')}>
    {#each labels.slice(0, 3) as label (label.id)}<Glyph dot={label.color} />{/each}{labels.length} labels
  </span>
{:else}
  {#each labels as label (label.id)}
    <span class="chip more"><Glyph dot={label.color} /><span class="cut">{label.name}</span></span>
  {/each}
{/if}
{#if module}
  <span class="chip more"><Box size={12} /><span class="cut">{module.name}</span></span>
{/if}
{#if fields.due && task.due_date}
  <span class={['chip', { red: app.isOverdue(task) }]}><Calendar size={12} />{dueText(task.due_date)}</span>
{/if}
{#if own && app.blocked.has(task.id)}
  <span class="chip orange" title="Waiting for an unfinished work item"><Ban size={12} />Blocked</span>
{/if}
{#if holds(task)}
  <span class={['chip', { orange: task.agent_session === 'blocked' }]} title="Held by {task.agent}{task.agent_session === 'blocked' ? ', which is blocked' : ''}">
    <Bot size={12} />{task.agent}
  </span>
{/if}
