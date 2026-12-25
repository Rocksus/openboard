// The app's state: what the server last said, which page is open, and every action. Pages read it and
// call it; nothing else talks to the server about projects and tasks.

import { ApiError, batch, call, listen, session, type Call, type User } from './api'
import { dropIndex, isOverdue, moved, noFilter, rowChange, shown, swimRows, type SwimRow } from './board'
import { dayFromToday } from './dates'
import { boardPrefs, prefs } from './prefs.svelte'
import type { Theme } from './theme'
import type { Label, Lane, Module, NewProject, Pin, PinKind, Project, Status, Task, TaskDraft } from './types'
import { ui } from './ui.svelte'

export const TABS = ['overview', 'board', 'modules', 'labels'] as const
export type Tab = (typeof TABS)[number]
type Page = 'home' | Tab | 'archived'

export interface DropTarget {
  laneId: string
  rowKey: string | null
  before: string | null
}

class App {
  gate = $state<'loading' | 'setup' | 'join' | 'login' | 'open' | 'offline'>('loading')
  user = $state.raw<User | null>(null)
  /** The code of a waiting `openboard-cli login`, from its link. */
  approving = $state<string | null>(null)
  online = $state(true)

  /** Every project, archived ones too. */
  allProjects = $state.raw<Project[]>([])
  lanes = $state.raw<Lane[]>([])
  labels = $state.raw<Label[]>([])
  allModules = $state.raw<Module[]>([])
  pins = $state.raw<Pin[]>([])
  tasks = $state.raw<Task[]>([])
  archived = $state.raw<Task[]>([])
  blocked = $state.raw<ReadonlySet<string>>(new Set())
  repository = $state.raw('')
  /** Every active project's tasks, for Home. */
  homeTasks = $state.raw<{ project: Project; tasks: Task[] }[]>([])

  page = $state<Page>('home')
  projectId = $state<string | null>(null)
  selectedId = $state<string | null>(null)
  filter = $state(noFilter())
  /** The project form's unsaved theme, shown while it is open. */
  preview = $state.raw<Theme | null>(null)
  systemDark = $state(false)
  /** Goes up with every reload, for parts that load their own data. */
  loads = $state(0)
  /** Today, as state: a page left open overnight moves on. */
  today = $state(dayFromToday(0))
  /** The project whose data is loaded, which trails `projectId` for a moment. */
  loadedProject = $state<string | null>(null)

  projects = $derived(this.allProjects.filter((project) => !project.archived))
  project = $derived(this.allProjects.find((project) => project.id === this.projectId) ?? null)
  modules = $derived(this.allModules.filter((module) => !module.archived))
  selected = $derived(this.tasks.find((task) => task.id === this.selectedId) ?? null)
  board = $derived(boardPrefs(this.projectId))
  dark = $derived(prefs.appearance === 'system' ? this.systemDark : prefs.appearance === 'dark')
  rows = $derived(swimRows(this.board.swimlanes, this.modules, this.labels))
  visibleLanes = $derived(this.lanes.filter((lane) => this.board.backlog || lane.status !== 'backlog'))
  tasksByLane = $derived(
    new Map(this.lanes.map((lane) => [lane.id, shown(this.tasks, lane, this.filter, this.board.doneDays)])),
  )

  #run = 0
  #wantedKey: string | null = null
  #wantedItem: number | null = null
  #stop: (() => void) | null = null
  /** Set while a card is dragged: a reload would move the board under it. */
  #held = false
  #missed = false

  // ---- start ----

  async start() {
    try {
      const { user, setup } = await session()
      this.user = user
      if (location.pathname === '/join') {
        this.gate = 'join'
        return
      }
      if (location.pathname === '/cli') this.approving = new URLSearchParams(location.search).get('code') ?? ''
      if (!user) {
        this.gate = setup ? 'setup' : 'login'
        return
      }
      this.#readAddress()
      await this.#load()
      this.gate = 'open'
      this.#stop?.()
      this.#stop = listen(
        () => void this.reload(),
        (on) => void this.#connection(on),
      )
    } catch (error) {
      if (this.gate !== 'open') this.gate = 'offline'
      ui.fail(error)
    }
  }

  async #connection(on: boolean) {
    this.online = on
    if (on) return
    // The event stream can't say why it failed; an ended session looks like a lost server.
    const now = await session().catch(() => null)
    if (now && !now.user) this.#ended()
  }

  /** The session is over: signed out elsewhere, a new password, or a removed account. */
  #ended() {
    this.#stop?.()
    this.#stop = null
    this.user = null
    ui.close()
    ui.menu = null
    this.gate = 'login'
  }

  #failed(error: unknown) {
    if (error instanceof ApiError && error.kind === 'unauthorized') this.#ended()
    else ui.fail(error)
  }

  // ---- address ----

  /** The address was read but what it names isn't loaded yet, so `address` is still the old one. */
  reading = $state(false)

  #readAddress() {
    const [, p, key, tab] = location.pathname.split('/')
    const item = Number(new URLSearchParams(location.search).get('item'))
    this.reading = true
    if (p === 'p' && key) {
      this.#wantedKey = decodeURIComponent(key).toUpperCase()
      this.#wantedItem = Number.isInteger(item) && item > 0 ? item : null
      if (this.#wantedItem === null) this.selectedId = null
      this.page = tab === 'archived' || TABS.includes(tab as Tab) ? (tab as Page) : 'board'
    } else {
      this.page = 'home'
      this.selectedId = null
    }
  }

  address = $derived.by(() => {
    if (this.page === 'home' || !this.project) return '/'
    const item = this.selected ? `?item=${this.selected.number}` : ''
    return `/p/${this.project.key}/${this.page}${item}`
  })

  /** Browser back and forward. */
  async readAddress() {
    this.#readAddress()
    await this.reload()
  }

  // ---- loading ----

  async reload() {
    if (this.#held) {
      this.#missed = true
      return
    }
    try {
      await this.#load()
    } catch (error) {
      this.reading = false
      this.#failed(error)
    }
  }

  async #load() {
    const run = ++this.#run
    this.today = dayFromToday(0)
    const projects = await call<Project[]>('projects')
    if (run !== this.#run) return
    const active = projects.filter((project) => !project.archived)

    let projectId = this.projectId
    if (this.#wantedKey !== null) {
      const wanted = projects.find((project) => project.key === this.#wantedKey)
      if (wanted) projectId = wanted.id
      else this.page = 'home'
      this.#wantedKey = null
    }
    if (!projects.some((project) => project.id === projectId)) {
      if (projectId) this.page = 'home'
      projectId = (active.find((project) => project.id === prefs.lastProject) ?? active[0])?.id ?? null
    }

    const calls: Call[] = projectId
      ? ['lanes', 'labels', 'modules', 'pins', 'tasks', 'blocked_task_ids', 'project_repository', 'archived_tasks'].map(
          (method) => ({ method, args: { project_id: projectId } }),
        )
      : []
    const home = this.page === 'home' ? active : []
    calls.push(...home.map((project) => ({ method: 'tasks', args: { project_id: project.id } })))
    const answers = calls.length > 0 ? await batch(calls) : []
    if (run !== this.#run) return

    this.allProjects = projects
    this.projectId = projectId
    this.loadedProject = projectId
    if (projectId) {
      this.lanes = answers[0] as Lane[]
      this.labels = answers[1] as Label[]
      this.allModules = answers[2] as Module[]
      this.pins = answers[3] as Pin[]
      this.tasks = answers[4] as Task[]
      this.blocked = new Set(answers[5] as string[])
      this.repository = answers[6] as string
      this.archived = answers[7] as Task[]
      prefs.lastProject = projectId
    }
    const offset = projectId ? 8 : 0
    if (this.page === 'home') {
      this.homeTasks = home.map((project, i) => ({ project, tasks: answers[offset + i] as Task[] }))
    }
    if (this.#wantedItem !== null) {
      this.selectedId = this.tasks.find((task) => task.number === this.#wantedItem)?.id ?? null
      this.#wantedItem = null
    }
    if (this.selectedId && !this.tasks.some((task) => task.id === this.selectedId)) this.selectedId = null
    if (this.filter.module && !this.modules.some((module) => module.id === this.filter.module)) this.filter.module = null
    this.filter.labels = this.filter.labels.filter((id) => this.labels.some((label) => label.id === id))
    this.reading = false
    this.loads++
  }

  hold() {
    this.#held = true
  }

  letGo() {
    this.#held = false
    if (this.#missed) {
      this.#missed = false
      void this.reload()
    }
  }

  /** Runs a change, says what went wrong, and shows the result. */
  async run<T>(work: () => Promise<T>): Promise<T | null> {
    // An answer on its way from before this change would show the old state again.
    this.#run++
    let result: T | null = null
    try {
      result = await work()
    } catch (error) {
      this.#failed(error)
    }
    await this.reload()
    return result
  }

  act<T>(method: string, args: unknown): Promise<T | null> {
    return this.run(() => call<T>(method, args))
  }

  // ---- navigation ----

  async go(page: Page, projectId = this.projectId) {
    ui.drawer = false
    ui.menu = null
    if (page === 'home' || projectId !== this.projectId) {
      this.selectedId = null
      this.filter = noFilter()
    }
    if (page === this.page && projectId === this.projectId) return
    this.page = page
    this.projectId = projectId
    await this.reload()
  }

  openProject(id: string) {
    return this.go(this.page === 'home' || this.page === 'archived' ? 'board' : this.page, id)
  }

  async openTask(task: Task) {
    if (task.archived_at !== null) return this.go('archived', task.project_id)
    if (this.page !== 'board' || task.project_id !== this.projectId) {
      await this.go('board', task.project_id)
      this.filter = noFilter()
    }
    this.selectedId = task.id
  }

  /** The board with only this module's or label's items. */
  async show(filter: { module?: string; label?: string }) {
    await this.go('board')
    this.filter = { ...noFilter(), module: filter.module ?? null, labels: filter.label ? [filter.label] : [] }
  }

  // ---- tasks ----

  key(task: Task): string {
    const project = this.allProjects.find((project) => project.id === task.project_id)
    return `${project?.key ?? '?'}-${task.number}`
  }

  isOverdue = (task: Task) => isOverdue(task, this.today)

  /** Saves only the fields in `change`; `from` is what the editor started with, when that isn't what
   *  the board shows now. An agent's edit to another field meanwhile stays. */
  editTask(task: Task, change: Partial<Task>, from: Partial<Task> = {}) {
    const base = { ...task, ...from }
    return this.act<Task>('update_task_from', { base, task: { ...base, ...change } })
  }

  setLabels(task: Task, ids: string[]) {
    return this.act('set_task_labels', { task_id: task.id, label_ids: ids })
  }

  toggleLabel(task: Task, id: string) {
    const has = task.label_ids.includes(id)
    return this.setLabels(task, has ? task.label_ids.filter((other) => other !== id) : [...task.label_ids, id])
  }

  /** To the top of a lane. */
  toLane(task: Task, lane: Lane) {
    if (task.lane_id === lane.id) return
    this.tasks = moved(this.tasks, task.id, lane, 0)
    return this.act('move_task', { id: task.id, lane_id: lane.id, index: 0 })
  }

  async drop(task: Task, from: SwimRow | null, target: DropTarget) {
    const lane = this.lanes.find((lane) => lane.id === target.laneId)
    if (!lane) return
    const row = this.rows.find((row) => row.key === target.rowKey) ?? null
    const change = rowChange(from, row)
    const visible = (this.tasksByLane.get(lane.id) ?? []).map((task) => task.id)
    const index = dropIndex(this.tasks, lane.id, task.id, target.before, visible)
    const now = this.tasks.filter((other) => other.lane_id === lane.id).findIndex((other) => other.id === task.id)
    if (!change && now === index) return
    this.tasks = moved(this.tasks, task.id, lane, index)
    const args = { id: task.id, lane_id: lane.id, index }
    await (change ? this.act('move_task_to_swimlane', { ...args, row: change }) : this.act('move_task', args))
  }

  async addTask(lane: Lane, title: string, atTop = prefs.newAtTop) {
    return this.act<Task>('create_task', { lane_id: lane.id, title, at_top: atTop })
  }

  createTask(lane: Lane, { label_ids, ...fields }: TaskDraft) {
    return this.run(async () => {
      let task = await call<Task>('create_task', { lane_id: lane.id, title: fields.title, at_top: prefs.newAtTop })
      task = await call<Task>('update_task_from', { base: task, task: { ...task, ...fields } })
      if (label_ids.length > 0) await call('set_task_labels', { task_id: task.id, label_ids })
      return task
    })
  }

  async archiveTask(task: Task) {
    const done = await this.act<Task>('archive_task', { id: task.id })
    if (done) {
      const undo = () => void this.act('restore_task', { id: task.id })
      ui.toast(`Archived ${this.key(task)}`, { title: 'Undo', run: undo })
    }
  }

  async deleteTask(task: Task, always = false) {
    if (always || prefs.confirmDelete) {
      const text = 'This can’t be undone. Archiving keeps it, with its history.'
      if (!(await ui.confirm(`Delete “${task.title}”?`, text, 'Delete'))) return
    }
    await this.act('delete_task', { id: task.id })
  }

  release(task: Task) {
    // Only the claim shown here: if another agent took it over since, nothing changes.
    return this.act('release_task', { id: task.id, agent: task.agent })
  }

  isPinned = (kind: PinKind, id: string) => this.pins.some((pin) => pin.kind === kind && pin.item_id === id)

  togglePin(kind: PinKind, id: string) {
    return this.act(this.isPinned(kind, id) ? 'unpin_item' : 'pin_item', { kind, item_id: id })
  }

  // ---- lanes, labels, modules ----

  async addLane() {
    if (!this.project) return
    const name = await ui.prompt('New lane', '', 'Add')
    if (name) await this.act('create_lane', { project_id: this.project.id, name, status: 'doing' satisfies Status })
  }

  async renameLane(lane: Lane) {
    const name = await ui.prompt('Rename lane', lane.name, 'Rename')
    if (name) await this.act('rename_lane', { id: lane.id, name })
  }

  async deleteLane(lane: Lane) {
    const board = this.lanes.filter((other) => other.status !== 'backlog')
    const index = board.findIndex((other) => other.id === lane.id)
    const next = board[index - 1] ?? board[index + 1] ?? this.lanes.find((other) => other.status === 'backlog')
    if (!next) return
    const count = this.tasks.filter((task) => task.lane_id === lane.id).length
    const text = count > 0 ? `Its ${count} work items move to ${next.name}.` : 'It has no work items.'
    if (await ui.confirm(`Delete the lane “${lane.name}”?`, text, 'Delete')) {
      await this.act('delete_lane', { id: lane.id, move_tasks_to: next.id })
    }
  }

  async deleteLabel(label: Label) {
    if (await ui.confirm(`Delete the label “${label.name}”?`, 'It is taken off every work item.', 'Delete')) {
      await this.act('delete_label', { id: label.id })
    }
  }

  async deleteModule(module: Module) {
    if (await ui.confirm(`Delete the module “${module.name}”?`, 'Its work items stay, without a module.', 'Delete')) {
      await this.act('delete_module', { id: module.id })
    }
  }

  // ---- projects ----

  async createProject(draft: NewProject) {
    const project = await this.act<Project>('create_project_from', { draft })
    if (project) await this.go('board', project.id)
    return project
  }

  async archiveProject(project: Project) {
    const archived = !project.archived
    await this.act('set_project_archived', { id: project.id, archived })
    if (archived && project.id === this.projectId) await this.go('home')
  }

  async deleteProject(project: Project) {
    const text = 'Its work items, lanes, labels, modules, and attachments go with it. This can’t be undone.'
    if (await ui.confirm(`Delete “${project.name}”?`, text, 'Delete')) await this.act('delete_project', { id: project.id })
  }
}

export const app = new App()
