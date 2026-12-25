<script lang="ts">
  import { app } from '../lib/app.svelte'
  import type { SwimRow } from '../lib/board'
  import { drag, press } from '../lib/drag.svelte'
  import { taskMenu } from '../lib/menus'
  import type { Task } from '../lib/types'
  import { ui } from '../lib/ui.svelte'
  import Chips from './Chips.svelte'
  import Glyph from './Glyph.svelte'

  let { task, row = null, lifted = false }: { task: Task; row?: SwimRow | null; lifted?: boolean } = $props()

  // A finger's hold drags; on some systems it also asks for a menu, which would open under the card.
  function menu(event: MouseEvent) {
    if ((event as PointerEvent).pointerType === 'touch') event.preventDefault()
    else ui.openMenu(event, taskMenu(task))
  }

  function keys(event: KeyboardEvent) {
    if (event.key !== 'Enter' || event.metaKey || event.ctrlKey) return
    event.preventDefault()
    app.selectedId = task.id
  }
</script>

<div
  class={['card', { chosen: app.selectedId === task.id && !lifted, compact: app.board.compact, lifted, away: drag.task?.id === task.id && !lifted }]}
  data-card={lifted ? undefined : task.id} role="button" tabindex={lifted ? -1 : 0} aria-label="{app.key(task)} {task.title}"
  onclick={() => (app.selectedId = task.id)} onkeydown={keys} oncontextmenu={menu}
  onpointerdown={(event) => press(event, task, row)}
>
  {#if app.board.fields.id}
    <div class="row"><Glyph kind={task.kind} /><span class="id dim">{app.key(task)}</span></div>
  {/if}
  <div class={['title', { dim: task.status === 'done' }]}>{task.title}</div>
  <div class="chips"><Chips {task} /></div>
</div>

<style>
  .card { display: grid; gap: 7px; padding: 11px 13px; margin-bottom: 8px; border-radius: 9px; background: var(--card); box-shadow: 0 0 0 1px var(--border); cursor: default; user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; touch-action: pan-x pan-y; }
  .card:hover { box-shadow: 0 0 0 1px color-mix(in srgb, currentColor 22%, transparent); }
  .chosen { box-shadow: 0 0 0 2px var(--accent) !important; }
  .compact { padding: 7px 10px; gap: 4px; }
  .away { opacity: 0.35; }
  .lifted { margin: 0; transform: rotate(1.5deg); box-shadow: 0 0 0 1px var(--border), 0 16px 40px rgb(0 0 0 / 0.3); }
  .id { font-size: 12px; font-weight: 550; }
  .title { font-size: 14px; font-weight: 600; line-height: 1.32; overflow-wrap: anywhere; }
  .chips { display: flex; flex-wrap: wrap; gap: 5px; }
  .chips:not(:has(*)) { display: none; }
</style>
