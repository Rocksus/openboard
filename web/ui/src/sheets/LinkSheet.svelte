<!-- A link from a work item to another one, or to evidence. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import Glyph from '../components/Glyph.svelte'
  import Modal from '../components/Modal.svelte'
  import { call } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import type { LinkKind, SearchResults, Task } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  let props: { task: Task } = $props()
  const task = untrack(() => props.task)
  const KINDS: [LinkKind | 'blocked', string][] = [['relates', 'Relates to'], ['blocks', 'Blocks'], ['blocked', 'Blocked by'], ['evidence', 'Evidence']]
  let kind = $state<LinkKind | 'blocked'>('relates')
  let text = $state('')
  let found = $state.raw<Task[]>([])

  $effect(() => {
    const query = text.trim()
    if (kind === 'evidence' || !query) {
      found = []
      return
    }
    let late = false
    const timer = setTimeout(async () => {
      const results = await call<SearchResults>('search', { query, limit: 12 }).catch(() => null)
      if (!late && results) found = results.tasks.filter((other) => other.id !== task.id)
    }, 120)
    return () => {
      late = true
      clearTimeout(timer)
    }
  })

  async function link(source: string, target: string | null, ref: string | null) {
    const args = { source_item: source, kind: kind === 'blocked' ? 'blocks' : kind, target_item: target, target_ref: ref }
    if (await app.act('create_item_link', args)) ui.close()
  }
  const pick = (other: Task) => (kind === 'blocked' ? link(other.id, task.id, null) : link(task.id, other.id, null))
  const submit = () => (kind === 'evidence' ? text.trim() && link(task.id, null, text.trim()) : found[0] && pick(found[0]))
</script>

<Modal title="Link {app.key(task)}" width={540}>
  <form class="form" onsubmit={(event) => (event.preventDefault(), void submit())}>
    <div class="kinds" role="radiogroup" aria-label="Kind of link">
      {#each KINDS as [value, title] (value)}
        <button type="button" class={['button', { on: kind === value }]} role="radio" aria-checked={kind === value} onclick={() => (kind = value)}>{title}</button>
      {/each}
    </div>
    <input class="field" data-first autocomplete="off" aria-label={kind === 'evidence' ? 'Address or path' : 'Find a work item'} placeholder={kind === 'evidence' ? 'https://… or a path' : 'Find a work item'} bind:value={text} />
    {#if kind === 'evidence'}
      <button class="button primary" disabled={!text.trim()}>Add</button>
    {:else}
      <div class="found">
        {#each found as other (other.id)}
          <button type="button" class="row" onclick={() => pick(other)}><Glyph status={other.status} size={14} /><span class="dim small">{app.key(other)}</span><span class="cut">{other.title}</span></button>
        {:else}<p class="dim">{text.trim() ? 'No work items found.' : 'Search by title, ID, or notes.'}</p>{/each}
      </div>
    {/if}
  </form>
</Modal>

<style>
  .kinds { display: flex; flex-wrap: wrap; gap: 6px; }
  .found { min-height: 180px; }
  .found button { width: 100%; min-height: 32px; padding: 0 8px; border-radius: 7px; }
  .found button:hover, .found button:focus-visible { background: var(--faint); }
</style>
