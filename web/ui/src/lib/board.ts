// What a board shows and where a dropped card lands. Plain functions, so the rules can be tested.

import type { Kind, Label, Lane, Module, Priority, Task } from './types'
import { PRIORITIES, PRIORITY_TITLE } from './types'

interface Filter {
  kinds: Kind[]
  priorities: Priority[]
  labels: string[]
  module: string | null
}

export const noFilter = (): Filter => ({ kinds: [], priorities: [], labels: [], module: null })

export const isFiltering = (f: Filter) =>
  f.kinds.length > 0 || f.priorities.length > 0 || f.labels.length > 0 || f.module !== null

export function matches(f: Filter, task: Task): boolean {
  return (
    (f.kinds.length === 0 || f.kinds.includes(task.kind)) &&
    (f.priorities.length === 0 || f.priorities.includes(task.priority)) &&
    (f.labels.length === 0 || f.labels.some((id) => task.label_ids.includes(id))) &&
    (f.module === null || task.module_id === f.module)
  )
}

const DAY = 24 * 60 * 60 * 1000

/** A lane's visible tasks, in order. Done lanes show the last `doneDays` days (0 shows all). */
export function shown(tasks: Task[], lane: Lane, filter: Filter, doneDays: number, now = Date.now()): Task[] {
  const cutoff = lane.status === 'done' && doneDays > 0 ? now - doneDays * DAY : null
  return tasks.filter(
    (task) =>
      task.lane_id === lane.id &&
      matches(filter, task) &&
      (cutoff === null || task.completed_at === null || task.completed_at >= cutoff),
  )
}

export const isOverdue = (task: Task, today: string) =>
  task.status !== 'done' && task.due_date !== null && task.due_date < today

/** The index `move_task` takes: counted in the whole lane, hidden cards included, without the moved
 *  one. `before` is the visible card it goes above; null puts it after the last visible one. */
export function dropIndex(tasks: Task[], laneId: string, moved: string, before: string | null, visible: string[]): number {
  const lane = tasks.filter((task) => task.lane_id === laneId && task.id !== moved)
  if (before !== null) {
    const index = lane.findIndex((task) => task.id === before)
    if (index >= 0) return index
  }
  const others = new Set(visible.filter((id) => id !== moved))
  const last = lane.findLastIndex((task) => others.has(task.id))
  return last >= 0 ? last + 1 : lane.length
}

/** The task list as it will be after the move, to show at once while the server saves it. */
export function moved(tasks: Task[], id: string, lane: Lane, index: number): Task[] {
  const task = tasks.find((task) => task.id === id)
  if (!task) return tasks
  const rest = tasks.filter((task) => task.id !== id)
  const inLane = rest.filter((task) => task.lane_id === lane.id)
  const next = inLane[index]
  const at = next ? rest.indexOf(next) : rest.length
  return rest.toSpliced(at, 0, { ...task, lane_id: lane.id, status: lane.status })
}

export type Swimlanes = 'none' | 'module' | 'priority' | 'label'

/** A swimlane's value as the server takes it (`move_task_to_swimlane`). */
type Row =
  | { by: 'module'; module_id: string | null }
  | { by: 'priority'; priority: Priority }
  | { by: 'label'; from: string | null; to: string | null }

export interface SwimRow {
  key: string
  title: string
  color?: string
  row: Row
}

export function swimRows(by: Swimlanes, modules: Module[], labels: Label[]): SwimRow[] {
  switch (by) {
    case 'module':
      return [
        ...modules.map((m) => ({ key: m.id, title: m.name, row: { by, module_id: m.id } })),
        { key: 'none', title: 'No module', row: { by, module_id: null } },
      ]
    case 'priority':
      return PRIORITIES.map((priority) => ({ key: priority, title: PRIORITY_TITLE[priority], row: { by, priority } }))
    case 'label':
      return [
        ...labels.map((l) => ({ key: l.id, title: l.name, color: l.color, row: { by, from: null, to: l.id } })),
        { key: 'none', title: 'No label', row: { by, from: null, to: null } },
      ]
    case 'none':
      return []
  }
}

export function inRow(task: Task, row: Row): boolean {
  switch (row.by) {
    case 'module':
      return task.module_id === row.module_id
    case 'priority':
      return task.priority === row.priority
    case 'label':
      return row.to === null ? task.label_ids.length === 0 : task.label_ids.includes(row.to)
  }
}

/** The change a drop makes, or null inside one row. A card with several labels shows in several rows:
 *  only the label it was dragged from is replaced. */
export function rowChange(source: SwimRow | null, target: SwimRow | null): Row | null {
  if (!source || !target || source.key === target.key) return null
  if (source.row.by === 'label' && target.row.by === 'label') return { ...target.row, from: source.row.to }
  return target.row
}

export const percent = (done: number, total: number) => (total === 0 ? 0 : Math.round((done / total) * 100))
