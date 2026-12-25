// The menus that show in several places, as data.

import Archive from '@lucide/svelte/icons/archive'
import ArrowLeft from '@lucide/svelte/icons/arrow-left'
import ArrowRight from '@lucide/svelte/icons/arrow-right'
import ArrowRightLeft from '@lucide/svelte/icons/arrow-right-left'
import Box from '@lucide/svelte/icons/box'
import Check from '@lucide/svelte/icons/check'
import Copy from '@lucide/svelte/icons/copy'
import Download from '@lucide/svelte/icons/download'
import Link from '@lucide/svelte/icons/link'
import Pencil from '@lucide/svelte/icons/pencil'
import Pin from '@lucide/svelte/icons/pin'
import Plus from '@lucide/svelte/icons/plus'
import Shapes from '@lucide/svelte/icons/shapes'
import Signal from '@lucide/svelte/icons/signal'
import Tag from '@lucide/svelte/icons/tag'
import Trash from '@lucide/svelte/icons/trash-2'
import Undo from '@lucide/svelte/icons/undo-2'
import Upload from '@lucide/svelte/icons/upload'
import Users from '@lucide/svelte/icons/users'
import { app } from './app.svelte'
import type { Kind, Label, Lane, Module, Priority, Project, Status, Task } from './types'
import { KIND_TITLE, KINDS, PRIORITIES, PRIORITY_TITLE, STATUS_TITLE } from './types'
import { copy, LINE, ui, type MenuItem } from './ui.svelte'

export const holds = (task: Task) => task.agent_session === 'working' || task.agent_session === 'blocked'

/** A task as it is now: a menu that stays open must not write from an old copy. */
const now = (task: Task) => app.tasks.find((other) => other.id === task.id) ?? task

export const laneItems = (task: Task): MenuItem[] =>
  app.lanes.map((lane) => ({
    title: lane.name,
    checked: now(task).lane_id === lane.id,
    run: () => void app.toLane(now(task), lane),
  }))

export const kindItems = (value: Kind, set: (kind: Kind) => void): MenuItem[] =>
  KINDS.map((kind) => ({ title: KIND_TITLE[kind], checked: kind === value, run: () => set(kind) }))

export const priorityItems = (value: Priority, set: (priority: Priority) => void): MenuItem[] =>
  PRIORITIES.map((priority) => ({ title: PRIORITY_TITLE[priority], checked: priority === value, run: () => set(priority) }))

export const moduleItems = (value: string | null, set: (id: string | null) => void): MenuItem[] => [
  { title: 'No module', checked: value === null, run: () => set(null) },
  // An archived module still shows on the tasks that have it.
  ...app.allModules
    .filter((module) => !module.archived || module.id === value)
    .map((module) => ({ title: module.name, checked: module.id === value, run: () => set(module.id) })),
]

export const labelItems = (has: (id: string) => boolean, toggle: (id: string) => void): MenuItem[] => [
  ...app.labels.map((label) => ({
    title: label.name,
    dot: label.color,
    checked: has(label.id),
    keep: true,
    run: () => toggle(label.id),
  })),
  ...(app.labels.length > 0 ? [LINE] : []),
  { title: 'New label…', icon: Plus, run: () => void newLabel(toggle) },
]

export async function newLabel(then?: (id: string) => void) {
  const name = await ui.prompt('New label', '', 'Add')
  if (!name || !app.project) return
  const used = new Set(app.labels.map((label) => label.color))
  const color = ['blue', 'green', 'orange', 'purple', 'red', 'teal', 'pink', 'yellow', 'indigo'].find((c) => !used.has(c))
  const label = await app.act<Label>('create_label', { project_id: app.project.id, name, color: color ?? 'gray' })
  if (label) then?.(label.id)
}

export const taskMenu = (task: Task) => (): MenuItem[] => {
  const t = now(task)
  return [
    { title: 'Edit…', icon: Pencil, run: () => ui.open({ kind: 'task', task: t }) },
    { title: 'Move to', icon: ArrowRightLeft, children: () => laneItems(t) },
    { title: 'Priority', icon: Signal, children: () => priorityItems(now(t).priority, (priority) => void app.editTask(now(t), { priority })) },
    { title: 'Type', icon: Shapes, children: () => kindItems(now(t).kind, (kind) => void app.editTask(now(t), { kind })) },
    {
      title: 'Labels',
      icon: Tag,
      children: () => labelItems((id) => now(t).label_ids.includes(id), (id) => void app.toggleLabel(now(t), id)),
    },
    { title: 'Module', icon: Box, children: () => moduleItems(now(t).module_id, (module_id) => void app.editTask(now(t), { module_id })) },
    LINE,
    { title: 'Copy ID', icon: Copy, run: () => void copy(app.key(t)) },
    { title: 'Add link…', icon: Link, run: () => ui.open({ kind: 'link', task: t }) },
    { title: app.isPinned('task', t.id) ? 'Unpin' : 'Pin to sidebar', icon: Pin, run: () => void app.togglePin('task', t.id) },
    ...(holds(t) ? [{ title: `Release from ${t.agent}`, icon: Undo, run: () => void app.release(t) }] : []),
    LINE,
    { title: 'Archive', icon: Archive, run: () => void app.archiveTask(t) },
    { title: 'Delete…', icon: Trash, danger: true, run: () => void app.deleteTask(t) },
  ]
}

export const laneMenu = (lane: Lane, fold: () => void, folded: boolean) => (): MenuItem[] => {
  const board = app.lanes.filter((other) => other.status !== 'backlog')
  const index = board.findIndex((other) => other.id === lane.id)
  const move = (by: number) => () => void app.act('move_lane', { id: lane.id, index: index + by })
  const items: MenuItem[] = [
    { title: folded ? 'Unfold' : 'Fold', run: fold },
    { title: 'Rename…', icon: Pencil, run: () => void app.renameLane(lane) },
  ]
  if (lane.status !== 'backlog') {
    const types: Status[] = ['todo', 'doing', 'done']
    items.push(
      {
        title: 'Counts as',
        icon: Check,
        children: () =>
          types.map((status) => ({
            title: STATUS_TITLE[status],
            checked: lane.status === status,
            run: () => void app.act('set_lane_status', { id: lane.id, status }),
          })),
      },
      { title: 'Move left', icon: ArrowLeft, disabled: index <= 0, run: move(-1) },
      { title: 'Move right', icon: ArrowRight, disabled: index >= board.length - 1, run: move(1) },
    )
  }
  items.push(LINE, { title: 'Add lane…', icon: Plus, run: () => void app.addLane() })
  if (lane.status !== 'backlog') {
    items.push({ title: 'Delete lane…', icon: Trash, danger: true, run: () => void app.deleteLane(lane) })
  }
  return items
}

export const moduleMenu = (module: Module) => (): MenuItem[] => [
  { title: 'Edit…', icon: Pencil, run: () => ui.open({ kind: 'module', module }) },
  ...(module.archived
    ? []
    : [{ title: app.isPinned('module', module.id) ? 'Unpin' : 'Pin to sidebar', icon: Pin, run: () => void app.togglePin('module', module.id) }]),
  {
    title: module.archived ? 'Restore' : 'Archive',
    icon: Archive,
    run: () => void app.act('set_module_archived', { id: module.id, archived: !module.archived }),
  },
  LINE,
  { title: 'Delete…', icon: Trash, danger: true, run: () => void app.deleteModule(module) },
]

export const projectMenu = (project: Project) => (): MenuItem[] => {
  const index = app.projects.findIndex((other) => other.id === project.id)
  const move = (by: number) => () => void app.act('move_project', { id: project.id, index: index + by })
  return [
    ...(project.owner ? [{ title: 'Project settings…', icon: Pencil, run: () => ui.open({ kind: 'project', project }) }] : []),
    { title: project.owner ? 'Share…' : 'People…', icon: Users, run: () => ui.open({ kind: 'share', project }) },
    ...(index >= 0
      ? [
          { title: 'Move left', icon: ArrowLeft, disabled: index === 0, run: move(-1) },
          { title: 'Move right', icon: ArrowRight, disabled: index === app.projects.length - 1, run: move(1) },
        ]
      : []),
    LINE,
    { title: 'Archived work items', icon: Archive, run: () => void app.go('archived', project.id) },
    { title: 'Import issues…', icon: Upload, run: () => void importIssues(project) },
    { title: 'Export project', icon: Download, run: () => location.assign(`/api/export?project=${project.id}`) },
    ...(project.owner
      ? [
          LINE,
          { title: project.archived ? 'Restore project' : 'Archive project', icon: Archive, run: () => void app.archiveProject(project) },
          { title: 'Delete project…', icon: Trash, danger: true, run: () => void app.deleteProject(project) },
        ]
      : []),
  ]
}

/** A file from Jira, Linear, or `gh issue list --json`, into a project there is. */
async function importIssues(project: Project) {
  const file = await pickFile('.csv,.json')
  if (!file) return
  const count = await app.act<number>('import_external', { project_id: project.id, content: await file.text() })
  if (count !== null) ui.toast(`Imported ${count} work items into ${project.name}`)
}

export function pickFile(accept: string): Promise<File | null> {
  return new Promise((done) => {
    const input = document.createElement('input')
    input.type = 'file'
    input.accept = accept
    input.onchange = () => done(input.files?.[0] ?? null)
    input.oncancel = () => done(null)
    input.click()
  })
}

export const colorItems = (names: string[], value: string, set: (color: string) => void): MenuItem[] =>
  names.map((color) => ({ title: color[0]!.toUpperCase() + color.slice(1), dot: color, checked: value === color, run: () => set(color) }))
