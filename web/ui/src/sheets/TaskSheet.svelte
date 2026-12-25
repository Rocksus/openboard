<!-- A new work item, or a larger editor for one. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import Glyph from '../components/Glyph.svelte'
  import Modal from '../components/Modal.svelte'
  import Notes from '../components/Notes.svelte'
  import Pick from '../components/Pick.svelte'
  import { app } from '../lib/app.svelte'
  import { kindItems, labelItems, moduleItems, priorityItems } from '../lib/menus'
  import { KIND_TITLE, PRIORITY_TITLE, type Task, type TaskDraft } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  let props: { task?: Task; laneId?: string } = $props()
  // What the sheet opened with. Someone else's edit meanwhile stays, since only changed fields are saved.
  const task = untrack(() => props.task)
  const start: TaskDraft = {
    title: task?.title ?? '',
    notes: task?.notes ?? '',
    kind: task?.kind ?? 'task',
    priority: task?.priority ?? 'none',
    due_date: task?.due_date ?? null,
    // From a board that shows one module or label, the new item belongs there too.
    module_id: task ? task.module_id : app.filter.module,
    label_ids: task ? [...task.label_ids] : [...app.filter.labels],
  }
  let draft = $state({ ...start, label_ids: [...start.label_ids] })
  let laneId = $state(
    untrack(() => props.laneId) ?? task?.lane_id ?? (app.lanes.find((lane) => lane.status === 'todo') ?? app.lanes[0])?.id,
  )
  let again = $state(false)
  let busy = $state(false)
  let field = $state<HTMLInputElement>()

  const lane = $derived(app.lanes.find((lane) => lane.id === laneId))
  const labels = $derived(app.labels.filter((label) => draft.label_ids.includes(label.id)))
  const module = $derived(app.allModules.find((module) => module.id === draft.module_id))
  const flip = (id: string) =>
    (draft.label_ids = draft.label_ids.includes(id) ? draft.label_ids.filter((other) => other !== id) : [...draft.label_ids, id])

  async function save() {
    const title = draft.title.trim()
    if (!title || !lane || busy) return
    busy = true
    const { label_ids, ...fields } = { ...$state.snapshot(draft), title }
    if (task) {
      const saved = await app.editTask({ ...task, ...start }, fields)
      if (saved && label_ids.toSorted().join() !== start.label_ids.toSorted().join()) await app.setLabels(task, label_ids)
      if (saved && lane.id !== task.lane_id) await app.toLane(task, lane)
      if (saved) ui.close()
    } else if (await app.createTask(lane, { ...fields, label_ids })) {
      if (again) {
        draft.title = draft.notes = ''
        field?.focus()
      } else ui.close()
    }
    busy = false
  }
</script>

<Modal title={task ? `Edit ${app.key(task)}` : `New work item in ${app.project?.name ?? ''}`} width={680}>
  <form id="task" class="form" onsubmit={(event) => (event.preventDefault(), void save())}>
    <input class="field title" data-first aria-label="Title" placeholder="Title" autocomplete="off" bind:value={draft.title} bind:this={field} />
    <div class="notes"><Notes value={draft.notes} live save={(notes) => (draft.notes = notes)} /></div>
    <div class="props">
      <Pick label="Status" items={() => app.lanes.map((other) => ({ title: other.name, checked: other.id === laneId, run: () => (laneId = other.id) }))}>
        {#if lane}<Glyph status={lane.status} size={14} />{lane.name}{/if}</Pick>
      <Pick label="Type" items={() => kindItems(draft.kind, (kind) => (draft.kind = kind))}><Glyph kind={draft.kind} size={14} />{KIND_TITLE[draft.kind]}</Pick>
      <Pick label="Priority" items={() => priorityItems(draft.priority, (priority) => (draft.priority = priority))}><Glyph priority={draft.priority} size={14} />{PRIORITY_TITLE[draft.priority]}</Pick>
      <Pick label="Labels" items={() => labelItems((id) => draft.label_ids.includes(id), flip)}>
        {#each labels as label (label.id)}<Glyph dot={label.color} /><span class="cut">{label.name}</span>{:else}Labels{/each}</Pick>
      <Pick label="Module" items={() => moduleItems(draft.module_id, (id) => (draft.module_id = id))}><span class="cut">{module?.name ?? 'Module'}</span></Pick>
      <label class="row"><span class="dim">Due</span><input class="date" type="date" aria-label="Due date" value={draft.due_date ?? ''} onchange={(event) => (draft.due_date = event.currentTarget.value || null)} /></label>
    </div>
  </form>
  {#snippet footer()}
    {#if !task}<label class="row grow"><input type="checkbox" bind:checked={again} />Create another</label>{/if}
    <button class="button" onclick={() => ui.close()}>Cancel</button>
    <button class="button primary" form="task" disabled={busy || !draft.title.trim()}>{task ? 'Save' : 'Create'}</button>
  {/snippet}
</Modal>

<style>
  .title { font-size: 16px; font-weight: 600; min-height: 40px; }
  .notes { min-height: 150px; }
  .props { display: flex; flex-wrap: wrap; gap: 8px; }
  .date { min-height: 28px; padding: 2px 8px; border: 0; border-radius: 8px; background: color-mix(in srgb, currentColor 8%, transparent); }
</style>
