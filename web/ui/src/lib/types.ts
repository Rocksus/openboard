// The core's models (core/src/model.rs) as they come over JSON.

export type Status = 'backlog' | 'todo' | 'doing' | 'done'
export type Priority = 'none' | 'low' | 'medium' | 'high' | 'urgent'
export type Kind = 'task' | 'bug' | 'feature' | 'improvement'
export type ThemeMode = 'auto' | 'light' | 'dark'
export type LinkKind = 'blocks' | 'relates' | 'evidence'
export type PinKind = 'task' | 'cycle' | 'module'

export interface NewProject {
  name: string
  key: string
  icon: string
  color: string
  theme_colors: string[]
  theme_mode: ThemeMode
  theme_intensity: number
  theme_grain: number
}

export interface Project extends NewProject {
  id: string
  notes: string
  archived: boolean
  sort_order: number
  created_at: number
  /** What the signed-in person is here, and how many people have the project. */
  owner: boolean
  people: number
}

export interface Member {
  name: string
  owner: boolean
}

/** A work item in the making. */
export interface TaskDraft {
  title: string
  notes: string
  kind: Kind
  priority: Priority
  due_date: string | null
  module_id: string | null
  label_ids: string[]
}

export interface Lane {
  id: string
  project_id: string
  name: string
  status: Status
  sort_order: number
}

export interface Label {
  id: string
  project_id: string
  name: string
  color: string
  sort_order: number
}

export interface Module {
  id: string
  project_id: string
  name: string
  description: string
  sort_order: number
  archived: boolean
}

export interface Pin {
  id: string
  project_id: string
  kind: PinKind
  item_id: string
  sort_order: number
}

export interface Task {
  id: string
  project_id: string
  lane_id: string
  number: number
  title: string
  notes: string
  status: Status
  priority: Priority
  due_date: string | null
  sort_order: number
  created_at: number
  completed_at: number | null
  commit_id: string | null
  commit_date: string | null
  label_ids: string[]
  kind: Kind
  cycle_id: string | null
  module_id: string | null
  archived_at: number | null
  agent: string
  agent_session: '' | 'working' | 'blocked' | 'idle'
}

export interface Change {
  task_id: string
  at: number
  field: string
  old_value: string
  new_value: string
  actor: string
  outcome: string
  seq?: number
}

export interface ItemLink {
  id: string
  source_item: string
  kind: LinkKind
  target_item: string | null
  target_ref: string | null
  created_at: number
}

export interface OutsideLink {
  id: string
  task_id: string
  connector: string
  outside_id: string
  url: string
}

export interface Attachment {
  id: string
  task_id: string
  filename: string
  storage_key: string
  mime_type: string
  size_bytes: number
  created_at: number
  /** The log entry it came with. */
  log_id: string | null
}

/** A comment in a task's log, by a person (`sam`) or an agent of theirs (`claude (sam)`). */
export interface LogEntry {
  id: string
  task_id: string
  actor: string
  text: string
  created_at: number
}

export interface CommitDetails {
  id: string
  repository: string
  text: string
  github_url: string | null
}

export interface SearchResults {
  projects: Project[]
  tasks: Task[]
  modules: Module[]
}

export const STATUSES: Status[] = ['backlog', 'todo', 'doing', 'done']
export const KINDS: Kind[] = ['task', 'feature', 'improvement', 'bug']
export const PRIORITIES: Priority[] = ['urgent', 'high', 'medium', 'low', 'none']

export const STATUS_TITLE: Record<Status, string> = {
  backlog: 'Backlog',
  todo: 'To Do',
  doing: 'In Progress',
  done: 'Done',
}
export const KIND_TITLE: Record<Kind, string> = {
  task: 'Task',
  feature: 'Feature',
  improvement: 'Improvement',
  bug: 'Bug',
}
export const PRIORITY_TITLE: Record<Priority, string> = {
  urgent: 'Urgent',
  high: 'High',
  medium: 'Medium',
  low: 'Low',
  none: 'No priority',
}
