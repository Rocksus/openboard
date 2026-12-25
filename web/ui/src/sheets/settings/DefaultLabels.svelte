<!-- The labels a project starts with when this person makes it. From then on they are the board's. -->
<script lang="ts">
  import X from '@lucide/svelte/icons/x'
  import Glyph from '../../components/Glyph.svelte'
  import { request } from '../../lib/api'
  import { app } from '../../lib/app.svelte'
  import { colorItems } from '../../lib/menus'
  import { COLORS } from '../../lib/theme'
  import { ui } from '../../lib/ui.svelte'

  interface DefaultLabel { name: string; color: string }

  let labels = $state.raw<DefaultLabel[]>([])
  let name = $state('')

  request<DefaultLabel[]>('GET', '/api/me/labels').then((saved) => (labels = saved), (error) => ui.fail(error))

  async function save(next: DefaultLabel[]) {
    const before = labels
    labels = next
    try {
      await request('PUT', '/api/me/labels', next)
      return true
    } catch (error) {
      labels = before
      ui.fail(error)
      return false
    }
  }
  const change = (index: number, part: Partial<DefaultLabel>) => save(labels.map((label, at) => (at === index ? { ...label, ...part } : label)))

  async function add() {
    const color = COLORS.find((color) => !labels.some((label) => label.color === color)) ?? 'gray'
    if (await save([...labels, { name: name.trim(), color }])) name = ''
  }
</script>

<p class="dim">Every project you create starts with a copy of these. After that the labels belong to the board: changing one here changes no board.</p>
<ul>
  {#each labels as label, index (label.name)}
    <li class="row">
      <button class="icon" aria-label="Color of {label.name}" aria-haspopup="menu" onclick={(event) => ui.openMenu(event, () => colorItems(COLORS, label.color, (color) => void change(index, { color })))}><Glyph dot={label.color} /></button>
      <input class="field" aria-label="Name" value={label.name} onchange={async (event) => { const field = event.currentTarget; if (!(await change(index, { name: field.value.trim() }))) field.value = label.name }} />
      <button class="icon" aria-label="Remove {label.name}" onclick={() => save(labels.filter((_, at) => at !== index))}><X size={14} /></button>
    </li>
  {/each}
</ul>
<form class="row" onsubmit={(event) => (event.preventDefault(), void add())}>
  <input class="field" aria-label="New label" placeholder="New label" autocomplete="off" bind:value={name} />
  <button class="button primary" disabled={!name.trim()}>Add</button>
</form>
{#if app.project && app.labels.length > 0}
  <button class="button" onclick={() => save(app.labels.map(({ name, color }) => ({ name, color })))}>Use the labels of {app.project.name}</button>
{/if}

<style>
  ul { margin: 0; padding: 0; list-style: none; display: grid; gap: 6px; }
  .button { justify-self: start; }
</style>
