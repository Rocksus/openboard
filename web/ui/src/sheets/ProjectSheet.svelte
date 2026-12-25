<!-- A new project, or the settings of one. The window shows the theme while it is being chosen. -->
<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus'
  import X from '@lucide/svelte/icons/x'
  import { untrack } from 'svelte'
  import Modal from '../components/Modal.svelte'
  import ProjectIcon from '../components/ProjectIcon.svelte'
  import { call } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { PROJECT_COLORS, token } from '../lib/theme'
  import type { NewProject, Project, ThemeMode } from '../lib/types'
  import { ui } from '../lib/ui.svelte'
  import IconPicker from './IconPicker.svelte'

  let props: { project: Project | null } = $props()
  const project = untrack(() => props.project)
  const fresh: NewProject = {
    name: '', key: '', icon: '📁', color: PROJECT_COLORS[app.allProjects.length % PROJECT_COLORS.length]!,
    theme_colors: [], theme_mode: 'auto', theme_intensity: 50, theme_grain: 0,
  }
  let draft = $state<NewProject>(project ? { ...project, theme_colors: [...project.theme_colors] } : fresh)
  let notes = $state(project?.notes ?? '')
  let repository = $state('')
  let hint = $state('')
  let picking = $state(false)
  let busy = $state(false)
  const MODES: [ThemeMode, string][] = [['auto', 'Auto'], ['light', 'Light'], ['dark', 'Dark']]

  let linked = ''
  if (project) {
    call<string>('project_repository', { project_id: project.id }).then((path) => (linked = repository = path), (error) => ui.fail(error))
  }

  $effect(() => {
    app.preview = $state.snapshot(draft)
  })
  $effect(() => () => (app.preview = null))
  $effect(() => {
    const name = draft.name.trim()
    if (project || !name) {
      hint = ''
      return
    }
    const timer = setTimeout(() => call<string>('suggest_project_key', { name }).then((key) => (hint = key), () => {}), 200)
    return () => clearTimeout(timer)
  })

  async function save() {
    if (busy || !draft.name.trim()) return
    busy = true
    const fields = $state.snapshot(draft)
    if (project) {
      const saved = await app.act('save_project_settings', {
        project: { ...project, ...fields, notes }, labels: [], new_label_name: '', new_label_color: 'blue',
        repository: (app.user?.admin ? repository.trim() : linked) || null,
      })
      if (saved) ui.close()
    } else if (await app.createProject(fields)) ui.close()
    busy = false
  }
</script>

<Modal title={project ? 'Project settings' : 'New project'} width={560}>
  <form id="project" class="form" onsubmit={(event) => (event.preventDefault(), void save())}>
    <div class="row">
      <button type="button" class="face" aria-label="Choose an icon" aria-expanded={picking} onclick={() => (picking = !picking)}><ProjectIcon icon={draft.icon} size={26} /></button>
      <input class="field big" data-first aria-label="Name" placeholder="Project name" autocomplete="off" bind:value={draft.name} />
      <input class="field key" aria-label="Key" placeholder={hint || 'KEY'} autocomplete="off" title="Starts every work item’s ID, like WEB-12. No two projects on this server can have the same." bind:value={draft.key} oninput={() => (draft.key = draft.key.toUpperCase())} />
    </div>
    {#if picking}<IconPicker icon={draft.icon} pick={(icon) => { draft.icon = icon; picking = false }} />{/if}
    {#if project}<label><span class="name">Description</span><textarea class="field" rows="3" bind:value={notes}></textarea></label>{/if}

    <div class="part"><span class="name">Color</span>
      <div class="row wrap" role="radiogroup" aria-label="Color">
        {#each PROJECT_COLORS as color (color)}
          <button type="button" class={['swatch', { on: draft.color === color && draft.theme_colors.length === 0 }]} role="radio" aria-checked={draft.color === color} aria-label={color} style:background={token(color, app.dark)} onclick={() => { draft.color = color; draft.theme_colors = [] }}></button>
        {/each}
        <span class="line"></span>
        {#each draft.theme_colors as color, index (index)}
          <span class="own"><input type="color" class="swatch" aria-label="Theme color {index + 1}" value={color} oninput={(event) => (draft.theme_colors[index] = event.currentTarget.value.toUpperCase())} />
            <button type="button" aria-label="Remove theme color {index + 1}" onclick={() => draft.theme_colors.splice(index, 1)}><X size={10} strokeWidth={3} /></button></span>
        {/each}
        {#if draft.theme_colors.length < 3}
          <button type="button" class="swatch add" aria-label="Add a theme color" title="Up to three colors of your own" onclick={() => draft.theme_colors.push(draft.theme_colors.at(-1) ?? token(draft.color, app.dark))}><Plus size={14} /></button>
        {/if}
      </div>
    </div>
    <div class="sliders">
      <label><span class="name">Intensity</span><input type="range" min="0" max="100" bind:value={draft.theme_intensity} /></label>
      <label><span class="name">Grain</span><input type="range" min="0" max="100" bind:value={draft.theme_grain} /></label>
      <label><span class="name">Sidebar</span><select class="field" bind:value={draft.theme_mode}>{#each MODES as [mode, title] (mode)}<option value={mode}>{title}</option>{/each}</select></label>
    </div>
    {#if project && app.user?.admin}
      <label><span class="name">Git repository on the server</span><input class="field" autocomplete="off" placeholder="/repos/website" bind:value={repository} />
        <span class="dim small">A folder the server can read, to link commits. With Docker, mount it into the container.</span></label>
    {/if}
    {#if !project}<p class="dim small">Starts with your default labels, which you can change in Settings.</p>{/if}
  </form>
  {#snippet footer()}
    <button class="button" onclick={() => ui.close()}>Cancel</button>
    <button class="button primary" form="project" disabled={busy || !draft.name.trim()}>{project ? 'Save' : 'Create'}</button>
  {/snippet}
</Modal>

<style>
  .face { display: grid; place-items: center; width: 44px; height: 44px; border-radius: 11px; background: var(--faint); flex: none; }
  .big { font-size: 16px; font-weight: 600; min-height: 44px; }
  .key { width: 92px; flex: none; min-height: 44px; text-align: center; font-weight: 600; }
  .wrap { flex-wrap: wrap; }
  .swatch { display: grid; place-items: center; width: 26px; height: 26px; padding: 0; border: 0; border-radius: 50%; overflow: hidden; }
  .swatch.on { outline: 2px solid currentColor; outline-offset: 2px; }
  input.swatch::-webkit-color-swatch-wrapper { padding: 0; }
  input.swatch::-webkit-color-swatch { border: 0; }
  input.swatch::-moz-color-swatch { border: 0; }
  .add { background: var(--faint); }
  .line { width: 1px; height: 20px; background: var(--border); margin: 0 4px; }
  .own { position: relative; display: grid; }
  .own button { position: absolute; inset: -5px -5px auto auto; display: grid; place-items: center; width: 15px; height: 15px; border-radius: 50%; background: var(--text); color: var(--page-flat); }
  .sliders { display: grid; grid-template-columns: 1fr 1fr 110px; gap: 16px; align-items: start; }
  .sliders label { display: grid; gap: 5px; }
  input[type='range'] { width: 100%; accent-color: var(--accent); min-height: 32px; }
  @media (max-width: 520px) { .sliders { grid-template-columns: 1fr 1fr; } }
</style>
