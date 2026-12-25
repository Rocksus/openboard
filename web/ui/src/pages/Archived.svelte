<script lang="ts">
  import Archive from '@lucide/svelte/icons/archive'
  import Glyph from '../components/Glyph.svelte'
  import { app } from '../lib/app.svelte'
  import { stamp } from '../lib/dates'
</script>

<div class="scroll pad">
  <div class="row"><h2>Archived work items</h2><span class="count">{app.archived.length}</span></div>
  {#each app.archived as task (task.id)}
    <div class="tile item">
      <Glyph kind={task.kind} /><span class="dim small">{app.key(task)}</span><span class="grow cut">{task.title}</span>
      <span class="dim small when">{task.archived_at ? stamp(task.archived_at) : ''}</span>
      <button class="button" onclick={() => app.act('restore_task', { id: task.id })}>Restore</button>
      <button class="button" onclick={() => app.deleteTask(task, true)}>Delete…</button>
    </div>
  {:else}
    <div class="empty"><Archive size={34} opacity={0.4} /><h2>Nothing archived</h2><p class="dim">Archived work items leave the board and keep their history.</p></div>
  {/each}
</div>

<style>
  .pad { gap: 8px; }
  .item { display: flex; align-items: center; gap: 10px; padding: 8px 14px; }
  @media (max-width: 640px) { .when { display: none; } }
</style>
