<script lang="ts">
  import Calendar from '@lucide/svelte/icons/calendar-days'
  import CircleAlert from '@lucide/svelte/icons/circle-alert'
  import Layers from '@lucide/svelte/icons/layers'
  import Bar from '../components/Bar.svelte'
  import Glyph from '../components/Glyph.svelte'
  import ProjectIcon from '../components/ProjectIcon.svelte'
  import TaskLine from '../components/TaskLine.svelte'
  import { app } from '../lib/app.svelte'
  import { percent } from '../lib/board'
  import { dayFromToday, greeting, parseDay } from '../lib/dates'
  import { projectMenu } from '../lib/menus'
  import { themeColors } from '../lib/theme'
  import type { Project, Task } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  const all = $derived(app.homeTasks.flatMap(({ project, tasks }) => tasks.map((task) => ({ project, task }))))
  const byDate = (a: { task: Task }, b: { task: Task }) => (a.task.due_date ?? '').localeCompare(b.task.due_date ?? '')
  const week = $derived((void app.today, dayFromToday(7)))
  const overdue = $derived(all.filter(({ task }) => app.isOverdue(task)).sort(byDate))
  const soon = $derived(
    all.filter(({ task }) => task.status !== 'done' && task.due_date && task.due_date >= app.today && task.due_date <= week).sort(byDate),
  )
  const doing = $derived(all.filter(({ task }) => task.status === 'doing'))
  const day = $derived(parseDay(app.today)!.toLocaleDateString('en-US', { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' }))
</script>

{#snippet lines(items: { project: Project; task: Task }[])}
  {#each items as { project, task } (task.id)}
    <TaskLine {task}>
      {#snippet end()}<span class="project-icon" title={project.name}><ProjectIcon icon={project.icon} size={16} /></span>{/snippet}
    </TaskLine>
  {:else}
    <p class="dim">Nothing here.</p>
  {/each}
{/snippet}

<div class="scroll pad">
  <header><h1>{(void app.loads, greeting())}</h1><p class="dim">{day}</p></header>
  {#if app.projects.length === 0}
    <div class="tile empty">
      <h2>No projects yet</h2>
      <p class="dim">A project holds a board, its modules, and its labels.</p>
      <button class="button primary" onclick={() => ui.open({ kind: 'project', project: null })}>New project</button>
      <p class="dim small">Moving from the Mac app? Import its export file in Settings.</p>
    </div>
  {:else}
    <div class="two">
      <section class="tile"><div class="head"><CircleAlert size={16} /><h2>Overdue</h2></div>{@render lines(overdue)}</section>
      <section class="tile"><div class="head"><Calendar size={16} /><h2>Due this week</h2></div>{@render lines(soon)}</section>
    </div>
    <section class="tile"><div class="head"><Glyph status="doing" /><h2>In progress</h2></div>{@render lines(doing)}</section>
    <section class="tile">
      <div class="head"><Layers size={16} /><h2>Projects</h2></div>
      <div class="projects">
        {#each app.homeTasks as { project, tasks } (project.id)}
          {const done = $derived(tasks.filter((task) => task.status === 'done').length)}
          <button class="project" onclick={() => app.openProject(project.id)} oncontextmenu={(event) => ui.openMenu(event, projectMenu(project))}>
            <span class="row"><ProjectIcon icon={project.icon} size={22} /><strong class="grow cut">{project.name}</strong><span class="dim small">{project.key}</span></span>
            <Bar {done} total={tasks.length} color={themeColors(project, app.dark)[0]} />
            <span class="row dim small"><span class="grow">{tasks.length - done} open</span>{percent(done, tasks.length)}%</span>
          </button>
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  .project-icon { display: inline-grid; }
  .two { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 380px), 1fr)); gap: 18px; align-items: start; }
  .projects { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 12px; }
  .project { display: grid; gap: 10px; padding: 13px 15px; border-radius: 10px; background: var(--faint); }
  .project:hover { background: color-mix(in srgb, currentColor 12%, transparent); }
</style>
