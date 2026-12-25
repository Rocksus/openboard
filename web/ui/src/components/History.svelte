<script lang="ts">
  import { app } from '../lib/app.svelte'
  import { ago, stamp } from '../lib/dates'
  import type { Change } from '../lib/types'

  let { history }: { history: Change[] } = $props()
  const newest = $derived(history.toSorted((a, b) => b.at - a.at || (b.seq ?? 0) - (a.seq ?? 0)))
  /** Fields whose entry the store can set back (core/src/restore.rs). */
  const RESTORES = new Set(['title', 'notes', 'status', 'type', 'priority', 'due date', 'module', 'labels', 'cycle'])
  const OUTCOME: Record<string, string> = {
    applied: 'from another device', older: 'kept, a newer edit won', refused: 'refused', renumbered: 'renumbered',
  }
  const text = (value: string) => (value.length > 160 ? `${value.slice(0, 160)}…` : value)
</script>

<ol>
  {#each newest as change, index (change.seq ?? index)}
    <li>
      <div class="row small">
        <strong>{change.field === 'created' ? 'Created' : change.field[0]!.toUpperCase() + change.field.slice(1)}</strong>
        {#if change.actor}<span class="count">{change.actor}</span>{/if}
        <span class="dim grow" title={stamp(change.at)}>{ago(change.at)}{change.outcome ? `, ${OUTCOME[change.outcome] ?? change.outcome}` : ''}</span>
        {#if change.seq && RESTORES.has(change.field)}
          <button class="again" title="Set this value again" onclick={() => app.act('restore_change', { change: `t${change.seq}` })}>Restore</button>
        {/if}
      </div>
      {#if change.old_value}<p class="old">{text(change.old_value)}</p>{/if}
      {#if change.new_value}<p>{text(change.new_value)}</p>{/if}
    </li>
  {/each}
</ol>

<style>
  ol { margin: 0; padding: 0; list-style: none; }
  li { padding: 9px 0; border-bottom: 1px solid var(--border); display: grid; gap: 3px; }
  p { white-space: pre-wrap; overflow-wrap: anywhere; }
  .old { text-decoration: line-through; opacity: 0.5; }
  .again { font-weight: 600; opacity: 0.7; }
  .again:hover { opacity: 1; text-decoration: underline; }
</style>
