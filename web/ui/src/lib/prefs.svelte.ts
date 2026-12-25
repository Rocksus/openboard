// How this browser shows things. The data itself lives on the server; these stay here.

import type { Swimlanes } from './board'

export type Appearance = 'system' | 'light' | 'dark'

export interface BoardPrefs {
  layout: 'board' | 'list'
  backlog: boolean
  compact: boolean
  swimlanes: Swimlanes
  /** Days a finished task stays on the board; 0 keeps all. */
  doneDays: number
  fields: { id: boolean; priority: boolean; due: boolean; labels: boolean; module: boolean }
}

const BOARD: BoardPrefs = {
  layout: 'board',
  backlog: true,
  compact: false,
  swimlanes: 'none',
  doneDays: 0,
  fields: { id: true, priority: true, due: true, labels: true, module: true },
}

interface Stored {
  appearance: Appearance
  accent: string
  sidebar: boolean
  sidebarWidth: number
  confirmDelete: boolean
  newAtTop: boolean
  /** Folded sidebar sections, lanes, and swimlanes, by key. */
  folded: Record<string, boolean>
  boards: Record<string, Partial<BoardPrefs>>
  lastProject: string | null
}

const DEFAULTS: Stored = {
  appearance: 'system',
  accent: 'blue',
  sidebar: true,
  sidebarWidth: 240,
  confirmDelete: true,
  newAtTop: false,
  folded: {},
  boards: {},
  lastProject: null,
}

const KEY = 'openboard'

function load(): Stored {
  try {
    return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') }
  } catch {
    return DEFAULTS
  }
}

export const prefs = $state(load())

/** Call once, inside an effect root. */
export function keepPrefs() {
  $effect(() => {
    const text = JSON.stringify(prefs)
    try {
      localStorage.setItem(KEY, text)
    } catch {
      // Private windows may refuse; the choice then lasts as long as the page.
    }
  })
}

export function boardPrefs(projectId: string | null): BoardPrefs {
  const own = projectId ? prefs.boards[projectId] : undefined
  return { ...BOARD, ...own, fields: { ...BOARD.fields, ...own?.fields } }
}

export function setBoard(projectId: string, change: Partial<BoardPrefs>) {
  prefs.boards[projectId] = { ...prefs.boards[projectId], ...change }
}

export const toggleFold = (key: string) => {
  if (prefs.folded[key]) delete prefs.folded[key]
  else prefs.folded[key] = true
}
