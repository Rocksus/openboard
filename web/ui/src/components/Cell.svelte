<!-- The cards of one lane, or of one lane in one swimlane, and where a dragged card would land. -->
<script lang="ts">
  import { drag } from '../lib/drag.svelte'
  import type { SwimRow } from '../lib/board'
  import type { Task } from '../lib/types'
  import Card from './Card.svelte'

  let { laneId, tasks, row = null, empty }: { laneId: string; tasks: Task[]; row?: SwimRow | null; empty: string } = $props()
  const over = $derived(drag.target?.laneId === laneId && drag.target.rowKey === (row?.key ?? null) ? drag.target : null)
</script>

{#each tasks as task (task.id)}
  {#if over?.before === task.id}<div class="here"></div>{/if}
  <Card {task} {row} />
{:else}
  {#if !over}<p class="none dim small">{empty}</p>{/if}
{/each}
{#if over && over.before === null}<div class="here"></div>{/if}

<style>
  .here { height: 3px; margin: -1px 2px 6px; border-radius: 2px; background: var(--accent); }
  .none { padding: 10px 6px; text-align: center; }
</style>
