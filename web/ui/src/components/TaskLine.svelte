<!-- A work item on one line, for lists. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { app } from '../lib/app.svelte'
  import { taskMenu } from '../lib/menus'
  import type { Task } from '../lib/types'
  import { ui } from '../lib/ui.svelte'
  import Chips from './Chips.svelte'
  import Glyph from './Glyph.svelte'

  let { task, chips = true, end }: { task: Task; chips?: boolean; end?: Snippet } = $props()
  const own = $derived(task.project_id === app.loadedProject)
</script>

<button
  class={['line', { chosen: task.id === app.selectedId }]}
  onclick={() => app.openTask(task)}
  oncontextmenu={(event) => own && ui.openMenu(event, taskMenu(task))}
>
  <Glyph kind={task.kind} />
  <span class="id dim">{app.key(task)}</span>
  <span class={['title grow cut', { dim: task.status === 'done' }]}>{task.title}</span>
  {#if chips}<span class="chips"><Chips {task} /></span>{/if}
  {@render end?.()}
</button>

<style>
  .line { container-type: inline-size; display: flex; align-items: center; gap: 9px; width: 100%; min-height: 34px; padding: 3px 8px; border-radius: 7px; }
  .line:hover { background: color-mix(in srgb, currentColor 6%, transparent); }
  .chosen { background: color-mix(in srgb, var(--accent) 16%, transparent) !important; }
  .id { font-size: 12px; font-weight: 550; min-width: 58px; }
  .title { font-weight: 500; }
  .chips { display: flex; gap: 5px; min-width: 0; flex: 0 1 auto; overflow: hidden; }
  /* In a narrow list the title comes first. */
  @container (max-width: 620px) { .chips :global(.more) { display: none; } }
  @container (max-width: 380px) { .chips { display: none; } }
</style>
