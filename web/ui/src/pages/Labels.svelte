<script lang="ts">
  import Tag from '@lucide/svelte/icons/tag'
  import Trash from '@lucide/svelte/icons/trash-2'
  import Bar from '../components/Bar.svelte'
  import Glyph from '../components/Glyph.svelte'
  import { app } from '../lib/app.svelte'
  import { colorItems, newLabel } from '../lib/menus'
  import { COLORS } from '../lib/theme'
  import type { Label } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  const save = (label: Label, change: Partial<Label>) => app.act('update_label', { label: { ...label, ...change } })
  const colors = (label: Label) => () => colorItems(COLORS, label.color, (color) => void save(label, { color }))

  async function rename(label: Label) {
    const name = await ui.prompt('Rename label', label.name, 'Rename')
    if (name && name !== label.name) await save(label, { name })
  }
</script>

<div class="scroll pad">
  <div class="row"><h2>Labels</h2><span class="count">{app.labels.length}</span><span class="grow"></span>
    <button class="button primary" onclick={() => newLabel()}>New label</button></div>
  {#each app.labels as label (label.id)}
    {const tasks = $derived(app.tasks.filter((task) => task.label_ids.includes(label.id)))}
    {const done = $derived(tasks.filter((task) => task.status === 'done').length)}
    <div class="tile label">
      <button class="icon" aria-label="Color of {label.name}" aria-haspopup="menu" title="Color" onclick={(event) => ui.openMenu(event, colors(label))}><Glyph dot={label.color} /></button>
      <button class="cut name" title="Rename" onclick={() => rename(label)}>{label.name}</button>
      <div class="grow"><Bar {done} total={tasks.length} /></div>
      <span class="dim small">{done}/{tasks.length}</span>
      <button class="button" onclick={() => app.show({ label: label.id })}>View on board</button>
      <button class="icon" aria-label="Delete {label.name}" title="Delete" onclick={() => app.deleteLabel(label)}><Trash size={14} /></button>
    </div>
  {:else}
    <div class="empty"><Tag size={34} opacity={0.4} /><h2>No labels</h2><p class="dim">Labels mark work items across lanes and modules.</p></div>
  {/each}
</div>

<style>
  .pad { gap: 9px; }
  .label { display: flex; align-items: center; gap: 10px; padding: 8px 12px; }
  .name { width: 150px; font-weight: 600; }
  @media (max-width: 640px) { .label .grow { display: none; } .name { flex: 1; width: auto; } }
</style>
