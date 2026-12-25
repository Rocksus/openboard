<!-- One project at a time, as in the Mac app: its pages, pins, modules, and labels, with every project
     along the bottom. -->
<script lang="ts">
  import Box from '@lucide/svelte/icons/box'
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import Columns from '@lucide/svelte/icons/columns-3'
  import Ellipsis from '@lucide/svelte/icons/ellipsis'
  import House from '@lucide/svelte/icons/house'
  import LayoutGrid from '@lucide/svelte/icons/layout-grid'
  import List from '@lucide/svelte/icons/list'
  import PanelLeft from '@lucide/svelte/icons/panel-left'
  import Plus from '@lucide/svelte/icons/plus'
  import Search from '@lucide/svelte/icons/search'
  import Settings from '@lucide/svelte/icons/settings'
  import Tag from '@lucide/svelte/icons/tag'
  import Users from '@lucide/svelte/icons/users'
  import type { Component } from 'svelte'
  import { app, type Tab } from '../lib/app.svelte'
  import { moduleMenu, projectMenu, taskMenu } from '../lib/menus'
  import { prefs, toggleFold } from '../lib/prefs.svelte'
  import { ui, type MenuItem } from '../lib/ui.svelte'
  import Glyph from './Glyph.svelte'
  import ProjectIcon from './ProjectIcon.svelte'

  const TABS: [Tab, string, Component][] = [
    ['overview', 'Overview', LayoutGrid], ['board', 'Board', Columns], ['modules', 'Modules', Box], ['labels', 'Labels', Tag],
  ]
  const open = $derived((lane: { module_id?: string | null; label?: string }) =>
    app.tasks.filter((t) => t.status !== 'done' && (lane.label ? t.label_ids.includes(lane.label) : t.module_id === lane.module_id)).length)
  const pins = $derived(
    app.pins.flatMap((pin) => {
      const task = pin.kind === 'task' ? app.tasks.find((task) => task.id === pin.item_id) : undefined
      const module = pin.kind === 'module' ? app.modules.find((module) => module.id === pin.item_id) : undefined
      return task || module ? [{ pin, task, module }] : []
    }),
  )

  /** Keeps the open project's icon in view when there are more than fit. */
  const here = (current: boolean) => (icon: HTMLElement) => {
    if (current) icon.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }

  function pinMenu(pin: { id: string }, index: number, rest: () => MenuItem[]) {
    const move = (by: number) => () => void app.act('move_pin', { id: pin.id, index: index + by })
    return () => [
      { title: 'Move up', disabled: index === 0, run: move(-1) },
      { title: 'Move down', disabled: index === pins.length - 1, run: move(1) },
      { title: '-' },
      ...rest(),
    ]
  }

  function resize(event: PointerEvent) {
    const from = event.clientX - prefs.sidebarWidth
    const handle = event.currentTarget as HTMLElement
    handle.setPointerCapture(event.pointerId)
    handle.onpointermove = (move) => (prefs.sidebarWidth = Math.max(210, Math.min(320, move.clientX - from)))
    handle.onpointerup = handle.onpointercancel = () => (handle.onpointermove = null)
  }
</script>

{#snippet title(key: string, text: string)}
  <button class="title dim small" aria-expanded={!prefs.folded[key]} onclick={() => toggleFold(key)}>
    {text}{#if prefs.folded[key]}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if}
  </button>
{/snippet}

<nav style:width="{prefs.sidebarWidth}px" aria-label="Sidebar">
  <div class="row head">
    <button class="icon" aria-label="Hide the sidebar" title="Hide the sidebar" onclick={() => (ui.drawer ? (ui.drawer = false) : (prefs.sidebar = false))}><PanelLeft size={16} /></button>
    <span class="grow"></span>
    <button class="icon" aria-label="Settings" title="Settings" onclick={() => ui.open({ kind: 'settings' })}><Settings size={16} /></button>
  </div>
  <button class="search dim" onclick={() => ui.open({ kind: 'palette' })}><Search size={14} /><span class="grow">Search</span></button>
  <button class={['line', { on: app.page === 'home' }]} aria-current={app.page === 'home' ? 'page' : undefined} onclick={() => app.go('home')}><House size={15} />Home</button>

  <div class="scroll">
    {#if app.project}
      {const project = $derived(app.project)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="project row" oncontextmenu={(event) => ui.openMenu(event, projectMenu(project))}>
        <ProjectIcon icon={project.icon} size={19} />
        <strong class="grow cut" title={project.name}>{project.name}</strong>
        {#if project.people > 1}
          <button class="people small" title="Shared with {project.people - 1} more" onclick={() => ui.open({ kind: 'share', project })}><Users size={12} />{project.people}</button>
        {/if}
        <button class="icon" aria-label="{project.name} menu" aria-haspopup="menu" onclick={(event) => ui.openMenu(event, projectMenu(project))}><Ellipsis size={15} /></button>
      </div>
      {#each TABS as [tab, name, Icon] (tab)}
        <button class={['line', { on: app.page === tab }]} aria-current={app.page === tab ? 'page' : undefined} onclick={() => app.go(tab)}><Icon size={15} />{name}</button>
      {/each}

      {#if pins.length > 0}
        {@render title('pins', 'Pinned')}
        {#if !prefs.folded.pins}
          {#each pins as { pin, task, module }, index (pin.id)}
            {#if task}
              <button class={['line', { on: app.page === 'board' && app.selectedId === task.id }]} onclick={() => app.openTask(task)} oncontextmenu={(event) => ui.openMenu(event, pinMenu(pin, index, taskMenu(task)))}>
                <Glyph status={task.status} size={14} /><span class="cut">{task.title}</span></button>
            {:else if module}
              <button class="line" onclick={() => app.show({ module: module.id })} oncontextmenu={(event) => ui.openMenu(event, pinMenu(pin, index, moduleMenu(module)))}>
                <Box size={14} /><span class="cut">{module.name}</span></button>
            {/if}
          {/each}
        {/if}
      {/if}
      {#if app.modules.length > 0}
        {@render title('modules', 'Modules')}
        {#if !prefs.folded.modules}
          {#each app.modules as module (module.id)}
            <button class={['line', { on: app.page === 'board' && app.filter.module === module.id }]} onclick={() => app.show({ module: module.id })} oncontextmenu={(event) => ui.openMenu(event, moduleMenu(module))}>
              <Box size={14} /><span class="grow cut">{module.name}</span><span class="dim small">{open({ module_id: module.id })}</span></button>
          {/each}
        {/if}
      {/if}
      {#if app.labels.length > 0}
        {@render title('labels', 'Labels')}
        {#if !prefs.folded.labels}
          {#each app.labels as label (label.id)}
            <button class={['line', { on: app.page === 'board' && app.filter.labels.includes(label.id) }]} onclick={() => app.show({ label: label.id })}>
              <span class="dot"><Glyph dot={label.color} /></span><span class="grow cut">{label.name}</span><span class="dim small">{open({ label: label.id })}</span></button>
          {/each}
        {/if}
      {/if}
    {/if}
  </div>

  <div class="row foot">
    <button class="icon" aria-label="All projects" title="All projects" onclick={() => ui.open({ kind: 'projects' })}><List size={16} /></button>
    <div class="spaces">
      {#each app.projects as project (project.id)}
        <button class={['icon', { here: project.id === app.projectId }]} aria-label={project.name} title={project.name} {@attach here(project.id === app.projectId)} onclick={() => app.openProject(project.id)} oncontextmenu={(event) => ui.openMenu(event, projectMenu(project))}>
          <ProjectIcon icon={project.icon} size={16} /></button>
      {/each}
    </div>
    <button class="icon" aria-label="New project" title="New project" onclick={() => ui.open({ kind: 'project', project: null })}><Plus size={17} /></button>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="edge" onpointerdown={resize}></div>
</nav>

<style>
  nav { position: relative; flex: none; display: flex; flex-direction: column; min-height: 0; gap: 2px; padding: 8px; color: var(--side-text); color-scheme: var(--side-scheme); }
  :global(.narrow) > nav { position: fixed; inset: 0 auto 0 0; z-index: 40; min-width: min(300px, 86vw); background: var(--window); box-shadow: 0 0 40px rgb(0 0 0 / 0.35); }
  .search { display: flex; align-items: center; gap: 8px; min-height: 30px; padding: 0 10px; margin-bottom: 4px; border-radius: 9px; background: var(--side-field); }
  .line { display: flex; align-items: center; gap: 9px; width: 100%; min-height: 30px; padding: 0 10px; border-radius: 8px; font-weight: 500; }
  .line:hover { background: var(--side-field); }
  .line.on { background: var(--side-chosen); }
  .dot { width: 14px; display: grid; place-items: center; flex: none; }
  .scroll { margin-top: 4px; }
  .project { padding: 6px 2px 6px 10px; font-size: 14px; }
  .people { display: inline-flex; align-items: center; gap: 3px; opacity: 0.7; }
  .title { display: flex; align-items: center; gap: 4px; padding: 14px 10px 4px; font-weight: 600; }
  .foot { gap: 2px; padding-top: 6px; }
  .spaces { flex: 1; display: flex; gap: 2px; overflow-x: auto; scrollbar-width: none; justify-content: safe center; }
  .spaces .icon { opacity: 0.6; }
  .spaces .here { opacity: 1; background: var(--side-chosen); }
  .edge { position: absolute; inset: 0 -4px 0 auto; width: 8px; cursor: col-resize; touch-action: none; z-index: 2; }
  @media (pointer: coarse) { .line { min-height: 38px; } .edge { display: none; } }
</style>
