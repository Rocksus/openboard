<script lang="ts">
  import Box from '@lucide/svelte/icons/box'
  import Calendar from '@lucide/svelte/icons/calendar-days'
  import ChartNoAxesColumn from '@lucide/svelte/icons/chart-no-axes-column'
  import CircleAlert from '@lucide/svelte/icons/circle-alert'
  import CircleCheck from '@lucide/svelte/icons/circle-check'
  import Tag from '@lucide/svelte/icons/tag'
  import Users from '@lucide/svelte/icons/users'
  import Bar from '../components/Bar.svelte'
  import Glyph from '../components/Glyph.svelte'
  import ProjectIcon from '../components/ProjectIcon.svelte'
  import TaskLine from '../components/TaskLine.svelte'
  import { app } from '../lib/app.svelte'
  import { percent } from '../lib/board'
  import { token } from '../lib/theme'
  import { STATUS_TITLE, STATUSES, type Status } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  const count = $derived(
    Object.fromEntries(STATUSES.map((status) => [status, app.tasks.filter((task) => task.status === status).length])) as Record<Status, number>,
  )
  const overdue = $derived(app.tasks.filter(app.isOverdue).length)
  const soon = $derived(
    app.tasks
      .filter((task) => task.status !== 'done' && task.due_date)
      .sort((a, b) => a.due_date!.localeCompare(b.due_date!))
      .slice(0, 6),
  )
  const finished = $derived(
    app.tasks.filter((task) => task.completed_at).sort((a, b) => b.completed_at! - a.completed_at!).slice(0, 6),
  )
  const parts = $derived(
    ([['done', 'green', 1], ['doing', 'orange', 1], ['todo', 'gray', 1], ['backlog', 'gray', 0.5]] as const).map(([status, color, opacity]) => ({
      status, opacity, color: token(color, app.dark), count: count[status],
    })),
  )
  const groups = $derived([
    { title: 'Labels', Icon: Tag, items: app.labels.map((l) => ({ id: l.id, name: l.name, color: l.color, tasks: app.tasks.filter((t) => t.label_ids.includes(l.id)), open: () => app.show({ label: l.id }) })) },
    { title: 'Modules', Icon: Box, items: app.modules.map((m) => ({ id: m.id, name: m.name, color: null, tasks: app.tasks.filter((t) => t.module_id === m.id), open: () => app.show({ module: m.id }) })) },
  ])
</script>

{#if app.project}
  <div class="scroll pad">
    <header>
      <ProjectIcon icon={app.project.icon} size={44} />
      <div class="grow"><h1 class="cut">{app.project.name}</h1><p class="dim notes">{app.project.notes || 'No description yet.'}</p></div>
      <button class="button" onclick={() => ui.open({ kind: 'share', project: app.project! })}><Users size={14} />{app.project.people > 1 ? `${app.project.people} people` : 'Share'}</button>
      {#if app.project.owner}<button class="button" onclick={() => ui.open({ kind: 'project', project: app.project })}>Edit project…</button>{/if}
    </header>
    <div class="stats">
      <div class="tile"><span class="row dim"><Glyph status="todo" />Open</span><b>{app.tasks.length - count.done}</b></div>
      <div class="tile"><span class="row" style:color="var(--orange)"><Glyph status="doing" />In progress</span><b>{count.doing}</b></div>
      <div class="tile"><span class="row" style:color="var(--red)"><CircleAlert size={16} />Overdue</span><b>{overdue}</b></div>
      <div class="tile"><span class="row" style:color="var(--green)"><Glyph status="done" />Done</span><b>{count.done}</b></div>
    </div>
    <section class="tile">
      <div class="head"><ChartNoAxesColumn size={16} /><h2>Progress</h2></div>
      <div class="parts">
        {#each parts.filter((part) => part.count > 0) as part (part.status)}
          <div style:flex={part.count} style:background={part.color} style:opacity={part.opacity} title="{STATUS_TITLE[part.status]}: {part.count}"></div>
        {/each}
      </div>
      <div class="row legend small">
        {#each parts as part (part.status)}<span class="row dim"><i style:background={part.color} style:opacity={part.opacity}></i>{STATUS_TITLE[part.status]} {part.count}</span>{/each}
        <span class="grow"></span><strong>{percent(count.done, app.tasks.length)}% done</strong>
      </div>
    </section>
    <div class="two">
      <section class="tile">
        <div class="head"><Calendar size={16} /><h2>Due soon</h2></div>
        {#each soon as task (task.id)}<TaskLine {task} />{:else}<p class="dim">Nothing has a due date.</p>{/each}
      </section>
      <section class="tile">
        <div class="head"><CircleCheck size={16} /><h2>Recently completed</h2></div>
        {#each finished as task (task.id)}<TaskLine {task} chips={false} />{:else}<p class="dim">Nothing finished yet.</p>{/each}
      </section>
      {#each groups as { title, Icon, items } (title)}
        <section class="tile">
          <div class="head"><Icon size={16} /><h2>{title}</h2></div>
          {#each items as item (item.id)}
            {const done = $derived(item.tasks.filter((task) => task.status === 'done').length)}
            <button class="group" onclick={item.open}>
              <span class="row">{#if item.color}<Glyph dot={item.color} />{/if}<strong class="grow cut">{item.name}</strong><span class="dim small">{done}/{item.tasks.length}</span></span>
              <Bar {done} total={item.tasks.length} />
            </button>
          {:else}<p class="dim">None yet.</p>{/each}
        </section>
      {/each}
    </div>
  </div>
{/if}

<style>
  header { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 16px; }
  .notes { white-space: pre-line; }
  .stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 14px; }
  .stats b { display: block; margin-top: 6px; font-size: 26px; }
  .parts { display: flex; gap: 2px; height: 11px; border-radius: 6px; overflow: hidden; background: var(--faint); }
  .legend { flex-wrap: wrap; gap: 4px 16px; margin-top: 10px; }
  i { width: 9px; height: 9px; border-radius: 50%; }
  .two { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr)); gap: 18px; align-items: start; }
  .group { display: grid; gap: 6px; width: 100%; padding: 6px 8px; margin: 0 -8px; width: calc(100% + 16px); border-radius: 7px; }
  .group:hover { background: var(--faint); }
</style>
