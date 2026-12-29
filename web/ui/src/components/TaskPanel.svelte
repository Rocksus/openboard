<script lang="ts">
  import Bot from '@lucide/svelte/icons/bot'
  import Box from '@lucide/svelte/icons/box'
  import Calendar from '@lucide/svelte/icons/calendar'
  import Copy from '@lucide/svelte/icons/copy'
  import Ellipsis from '@lucide/svelte/icons/ellipsis'
  import GitCommit from '@lucide/svelte/icons/git-commit-horizontal'
  import Shapes from '@lucide/svelte/icons/shapes'
  import Signal from '@lucide/svelte/icons/signal'
  import CircleDashed from '@lucide/svelte/icons/circle-dashed'
  import Tag from '@lucide/svelte/icons/tag'
  import X from '@lucide/svelte/icons/x'
  import { attachmentUrl, batch, call, upload } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { stamp } from '../lib/dates'
  import { holds, kindItems, labelItems, laneItems, moduleItems, priorityItems, taskMenu } from '../lib/menus'
  import { KIND_TITLE, PRIORITY_TITLE, type Attachment, type Change, type CommitDetails, type ItemLink, type LogEntry, type OutsideLink, type Task } from '../lib/types'
  import { copy, ui } from '../lib/ui.svelte'
  import Attachments from './Attachments.svelte'
  import Glyph from './Glyph.svelte'
  import History from './History.svelte'
  import Links from './Links.svelte'
  import Log from './Log.svelte'
  import Notes from './Notes.svelte'
  import Pick from './Pick.svelte'

  // Made anew for every task, so an unsaved title or note is saved to the task it was typed in.
  let { task }: { task: Task } = $props()

  const TABS = { details: 'Details', log: 'Log', history: 'History' }
  let tab = $state<keyof typeof TABS>('details')
  let log = $state.raw<LogEntry[]>([])
  let logTab = $state<ReturnType<typeof Log>>()
  let history = $state.raw<Change[]>([])
  let links = $state.raw<ItemLink[]>([])
  let outside = $state.raw<OutsideLink[]>([])
  let attachments = $state.raw<Attachment[]>([])
  let others = $state.raw<Record<string, Task>>({})
  let over = $state(false)
  let title = $state<string | null>(null)
  let titleBase = ''
  let timer: ReturnType<typeof setTimeout> | undefined

  const lane = $derived(app.lanes.find((lane) => lane.id === task.lane_id))
  const labels = $derived(app.labels.filter((label) => task.label_ids.includes(label.id)))
  const module = $derived(app.allModules.find((module) => module.id === task.module_id))

  $effect(() => {
    void app.loads
    void load(task.id)
  })

  let run = 0
  async function load(id: string) {
    const mine = ++run
    try {
      const args = { task_id: id }
      const [changes, itemLinks, outsideLinks, files, entries] = (await batch([
        { method: 'task_history', args },
        { method: 'item_links', args },
        { method: 'outside_links', args: { ...args, connector: null } },
        { method: 'attachments', args },
        { method: 'task_log', args },
      ])) as [Change[], ItemLink[], OutsideLink[], Attachment[], LogEntry[]]
      const ids = [...new Set(itemLinks.flatMap((link) => [link.source_item, link.target_item]))].filter((other) => other && other !== id)
      // The other end can be in any project.
      const found = ids.length > 0 ? ((await batch(ids.map((id) => ({ method: 'task', args: { id } })))) as (Task | null)[]) : []
      if (mine !== run) return
      history = changes
      links = itemLinks
      outside = outsideLinks
      attachments = files
      log = entries
      others = Object.fromEntries(found.filter((task) => task !== null).map((task) => [task.id, task]))
    } catch (error) {
      if (mine === run) ui.fail(error)
    }
  }

  function saveTitle() {
    clearTimeout(timer)
    const text = title?.trim()
    if (title === null || text === titleBase) return
    // An empty title is refused; the old one comes back on leaving the field.
    if (text) void app.editTask(task, { title: text }, { title: titleBase })
    if (text) titleBase = text
  }

  $effect(() => () => saveTitle())

  async function attach(files: Iterable<File>) {
    for (const file of files) {
      try {
        await upload<Attachment>(task.id, file, file.name)
      } catch (error) {
        ui.fail(error)
      }
    }
    await app.reload()
  }

  async function attachImage(file: File): Promise<string | null> {
    try {
      const saved = await upload<Attachment>(task.id, file, file.name || 'image.png')
      attachments = [...attachments, saved]
      const alt = saved.filename.replace(/\.[^.]*$/, '').replace(/[[\]\r\n]/g, ' ').trim()
      return `![${alt}](attachments/${saved.storage_key})`
    } catch (error) {
      ui.fail(error)
      return null
    }
  }

  const image = (key: string) => {
    const attachment = attachments.find((attachment) => attachment.storage_key === key)
    return attachment ? attachmentUrl(attachment) : null
  }

  async function setCommit() {
    const id = await ui.prompt('Link a commit', task.commit_id ?? '', 'Link', `A commit ID in ${app.repository}`)
    if (id) await app.act('set_task_commit', { task, commit_id: id })
  }

  async function showCommit() {
    try {
      const args = { project_id: task.project_id, id: task.commit_id }
      ui.open({ kind: 'commit', details: await call<CommitDetails>('commit_details', args) })
    } catch (error) {
      ui.fail(error)
    }
  }

  function dropped(event: DragEvent) {
    event.preventDefault()
    over = false
    const files = [...(event.dataTransfer?.files ?? [])]
    if (logTab) logTab.take(files)
    else void attach(files)
  }
</script>

<svelte:window onpagehide={saveTitle} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<aside class={{ over }} aria-label="Work item" ondragover={(event) => event.dataTransfer?.types.includes('Files') && (event.preventDefault(), (over = true))}
  ondragleave={(event) => !event.currentTarget.contains(event.relatedTarget as Node) && (over = false)} ondrop={dropped}>
  <div class="row top">
    <div class="tabs" role="tablist">
      {#each Object.entries(TABS) as [name, title] (name)}
        <button role="tab" aria-selected={tab === name} class={{ on: tab === name }} onclick={() => (tab = name as keyof typeof TABS)}>{title}{#if name === 'log' && log.length > 0}{' '}<span class="number">{log.length}</span>{/if}</button>
      {/each}
    </div>
    <button class="icon" aria-label="Work item menu" aria-haspopup="menu" onclick={(event) => ui.openMenu(event, taskMenu(task))}><Ellipsis size={16} /></button>
    <button class="icon" aria-label="Close" title="Close (Esc)" onclick={() => (app.selectedId = null)}><X size={16} /></button>
  </div>

  <div class="body">
    <button class="id dim" title="Copy ID" onclick={() => copy(app.key(task))}>{app.key(task)}<Copy size={12} /></button>
    <textarea
      class="title" rows="1" aria-label="Title" value={title ?? task.title}
      onfocus={() => (title = titleBase = task.title)}
      oninput={(event) => { title = event.currentTarget.value.replace(/\n/g, ' '); clearTimeout(timer); timer = setTimeout(saveTitle, 2000) }}
      onblur={() => { saveTitle(); title = null }}
      onkeydown={(event) => {
        if (event.key === 'Enter' && !event.isComposing) { event.preventDefault(); event.currentTarget.blur() }
        if (event.key === 'Escape') { event.stopPropagation(); title = titleBase; event.currentTarget.blur() }
      }}
    ></textarea>

    {#if tab === 'history'}
      <History {history} />
    {:else if tab === 'log'}
      <Log bind:this={logTab} {task} {log} {attachments} {image} />
    {:else}
      {#if holds(task)}
        <div class={['held', { orange: task.agent_session === 'blocked' }]}>
          <Bot size={15} /><span class="grow">{task.agent} {task.agent_session === 'blocked' ? 'is blocked on this' : 'is working on this'}</span>
          <button class="button" onclick={() => app.release(task)}>Release</button>
        </div>
      {/if}
      <dl>
        <dt><CircleDashed size={14} />Status</dt>
        <dd><Pick label="Status" items={() => laneItems(task)}><Glyph status={task.status} size={14} /><span class="cut">{lane?.name}</span></Pick></dd>
        <dt><Shapes size={14} />Type</dt>
        <dd><Pick label="Type" items={() => kindItems(task.kind, (kind) => void app.editTask(task, { kind }))}><Glyph kind={task.kind} size={14} />{KIND_TITLE[task.kind]}</Pick></dd>
        <dt><Signal size={14} />Priority</dt>
        <dd><Pick label="Priority" items={() => priorityItems(task.priority, (priority) => void app.editTask(task, { priority }))}><Glyph priority={task.priority} size={14} />{PRIORITY_TITLE[task.priority]}</Pick></dd>
        <dt><Tag size={14} />Labels</dt>
        <dd>
          <Pick label="Labels" items={() => labelItems((id) => task.label_ids.includes(id), (id) => void app.toggleLabel(task, id))}>
            {#each labels as label (label.id)}<Glyph dot={label.color} /><span class="cut">{label.name}</span>{:else}<span class="dim">None</span>{/each}
          </Pick>
        </dd>
        <dt><Calendar size={14} />Due date</dt>
        <dd>
          <input class={['date', { late: app.isOverdue(task) }]} type="date" aria-label="Due date" value={task.due_date ?? ''}
            onchange={(event) => app.editTask(task, { due_date: event.currentTarget.value || null })} />
          {#if task.due_date}<button class="icon" aria-label="No due date" onclick={() => app.editTask(task, { due_date: null })}><X size={13} /></button>{/if}
        </dd>
        <dt><Box size={14} />Module</dt>
        <dd><Pick label="Module" items={() => moduleItems(task.module_id, (module_id) => void app.editTask(task, { module_id }))}><span class={['cut', { dim: !module }]}>{module?.name ?? 'None'}</span></Pick></dd>
        {#if app.repository || task.commit_id}
          <dt><GitCommit size={14} />Commit</dt>
          <dd>
            {#if task.commit_id}
              <button class="mono" title="Show commit" onclick={app.repository ? showCommit : () => copy(task.commit_id!)}>{task.commit_id.slice(0, 7)}</button>
              <button class="icon" aria-label="Copy commit ID" onclick={() => copy(task.commit_id!)}><Copy size={12} /></button>
              <button class="icon" aria-label="Unlink commit" onclick={() => app.act('set_task_commit', { task, commit_id: null })}><X size={13} /></button>
            {:else}<button class="button" onclick={setCommit}>Link…</button>{/if}
          </dd>
        {/if}
      </dl>

      <section>
        <h2>Notes</h2>
        <Notes value={task.notes} save={(notes, from) => void app.editTask(task, { notes }, { notes: from })} {image} attach={attachImage} />
      </section>
      <Attachments attachments={attachments.filter((attachment) => !attachment.log_id)} add={attach} />
      <Links {task} {links} {outside} {others} />
      <p class="dim small times">
        Created {stamp(task.created_at)}{#if task.completed_at}<br />Completed {stamp(task.completed_at)}{/if}
        {#if task.commit_date}<br />Committed {stamp(Date.parse(task.commit_date))}{/if}
      </p>
    {/if}
  </div>
</aside>

<style>
  aside { display: flex; flex-direction: column; min-width: 0; min-height: 0; color: var(--side-text); color-scheme: var(--side-scheme); --border: color-mix(in srgb, currentColor 16%, transparent); }
  .over { outline: 2px dashed var(--accent); outline-offset: -5px; border-radius: 12px; }
  .top { padding: 10px 10px 6px 14px; gap: 4px; }
  .tabs { flex: 1; display: grid; grid-template-columns: repeat(3, 1fr); gap: 2px; padding: 2px; border-radius: 15px; background: var(--side-field); margin-right: 4px; }
  .tabs button { min-height: 25px; border-radius: 13px; text-align: center; font-weight: 550; }
  .tabs .on { background: var(--accent); color: white; }
  .number { font-size: 11px; opacity: 0.7; }
  .body { flex: 1; overflow: auto; padding: 8px 16px 28px 18px; display: flex; flex-direction: column; gap: 14px; }
  .id { display: inline-flex; align-items: center; gap: 6px; align-self: flex-start; font-weight: 600; font-size: 12px; }
  /* Not squeezed by what's below it when the panel scrolls. */
  .title { flex: none; width: calc(100% + 12px); margin: -10px -6px 0; padding: 4px 6px; border: 0; border-radius: 7px; background: none; resize: none; field-sizing: content; font-size: 18px !important; font-weight: 700; line-height: 1.3; }
  .title:hover, .title:focus { background: var(--side-field); }
  .title:focus { outline: none; }
  .held { display: flex; align-items: center; gap: 8px; padding: 6px 6px 6px 11px; border-radius: 10px; background: var(--side-field); font-weight: 550; }
  .held.orange { color: var(--orange); }
  dl { display: grid; grid-template-columns: 96px minmax(0, 1fr); margin: 0; }
  dt, dd { display: flex; align-items: center; gap: 7px; min-height: 38px; margin: 0; border-bottom: 1px solid var(--border); }
  dt:last-of-type, dd:last-of-type { border: 0; }
  dt { font-weight: 500; }
  dt :global(svg) { opacity: 0.65; }
  dd { justify-content: flex-end; gap: 3px; }
  .date { min-height: 28px; padding: 2px 8px; border: 0; border-radius: 8px; background: var(--side-field); }
  .late { color: var(--red); font-weight: 600; }
  section { display: grid; gap: 6px; }
  .times { line-height: 1.7; }
</style>
