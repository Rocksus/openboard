<!-- Search over every project this person has. -->
<script lang="ts">
  import Box from '@lucide/svelte/icons/box'
  import Search from '@lucide/svelte/icons/search'
  import { tick } from 'svelte'
  import Glyph from '../components/Glyph.svelte'
  import Modal from '../components/Modal.svelte'
  import ProjectIcon from '../components/ProjectIcon.svelte'
  import { call } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import type { Module, Project, SearchResults, Task } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  type Hit = { key: string; run: () => void } & ({ project: Project } | { task: Task } | { module: Module })

  let query = $state('')
  let found = $state.raw<SearchResults | null>(null)
  let at = $state(0)
  let list = $state<HTMLElement>()

  $effect(() => {
    const text = query.trim()
    if (!text) {
      found = null
      return
    }
    let late = false
    const timer = setTimeout(async () => {
      try {
        const results = await call<SearchResults>('search', { query: text, limit: 30 })
        if (!late) [found, at] = [results, 0]
      } catch (error) {
        if (!late) ui.fail(error)
      }
    }, 80)
    return () => {
      late = true
      clearTimeout(timer)
    }
  })

  const hits = $derived<Hit[]>([
    ...(found?.projects ?? app.projects).map((project) => ({ key: project.id, project, run: () => void app.openProject(project.id) })),
    ...(found?.tasks ?? []).map((task) => ({ key: task.id, task, run: () => void app.openTask(task) })),
    ...(found?.modules ?? []).map((module) => ({
      key: module.id,
      module,
      run: async () => {
        await app.go('board', module.project_id)
        await app.show({ module: module.id })
      },
    })),
  ])

  function pick(hit: Hit | undefined) {
    if (!hit) return
    ui.close()
    hit.run()
  }

  function keys(event: KeyboardEvent) {
    if (event.key === 'Enter' && !event.isComposing) pick(hits[at])
    else if (event.key === 'ArrowDown') at = Math.min(at + 1, hits.length - 1)
    else if (event.key === 'ArrowUp') at = Math.max(at - 1, 0)
    else return
    event.preventDefault()
    void tick().then(() => list?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' }))
  }
</script>

<Modal title="Search" top width={620}>
  <div class="row query"><Search size={17} opacity={0.6} />
    <input data-first role="combobox" aria-label="Search" aria-expanded="true" aria-controls="hits" aria-activedescendant={hits[at] ? `hit-${at}` : undefined} autocomplete="off" placeholder="Search work items, projects, and modules" bind:value={query} onkeydown={keys} /></div>
  <div class="hits" id="hits" role="listbox" aria-label="Results" bind:this={list}>
    {#each hits as hit, index (hit.key)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class={['hit row', { on: index === at }]} id="hit-{index}" role="option" tabindex="-1" aria-selected={index === at} onclick={() => pick(hit)} onpointermove={() => (at = index)}>
        {#if 'project' in hit}<ProjectIcon icon={hit.project.icon} size={16} /><span class="grow cut">{hit.project.name}</span><span class="dim small">Project</span>
        {:else if 'task' in hit}<Glyph status={hit.task.status} size={15} /><span class="dim small">{app.key(hit.task)}</span><span class="grow cut">{hit.task.title}</span>
        {:else}<Box size={15} /><span class="grow cut">{hit.module.name}</span><span class="dim small">Module</span>{/if}
      </div>
    {:else}<p class="dim none">{query.trim() ? 'Nothing found.' : 'No projects yet.'}</p>{/each}
  </div>
</Modal>

<style>
  .query { padding: 0 18px; border-bottom: 1px solid var(--border); }
  input { flex: 1; min-width: 0; min-height: 52px; border: 0; background: none; outline: none; font-size: 16px; }
  .hits { overflow: auto; padding: 8px; max-height: min(420px, 60dvh); }
  .hit { min-height: 36px; padding: 0 11px; border-radius: 8px; cursor: pointer; }
  .on { background: color-mix(in srgb, var(--accent) 20%, transparent); }
  .none { padding: 18px; text-align: center; }
</style>
