// What is open over the page: one sheet, one menu, one question, and short messages.

import type { Component } from 'svelte'
import type { CommitDetails, Module, Project, Task } from './types'

export interface MenuItem {
  title: string
  icon?: Component
  /** A color token shown as a dot. */
  dot?: string
  checked?: boolean
  danger?: boolean
  disabled?: boolean
  /** The menu stays open after a click, for switches. */
  keep?: boolean
  run?: () => void
  children?: () => MenuItem[]
}

/** A line between groups. */
export const LINE: MenuItem = { title: '-' }

interface Menu {
  x: number
  y: number
  /** Kept clear of the menu: the button it belongs to. */
  anchor: DOMRect | null
  /** Read again as state changes, so switches show their new value. */
  items: () => MenuItem[]
  title?: string
}

type Sheet =
  | { kind: 'task'; laneId?: string; task?: Task }
  | { kind: 'project'; project: Project | null }
  | { kind: 'projects' }
  | { kind: 'module'; module: Module | null }
  | { kind: 'link'; task: Task }
  | { kind: 'commit'; details: CommitDetails }
  | { kind: 'share'; project: Project }
  | { kind: 'settings'; pane?: string }
  | { kind: 'palette' }

interface Question {
  title: string
  text?: string
  confirm: string
  danger?: boolean
  /** Asks for a text, starting with this one. */
  value?: string
  answer: (value: string | null) => void
}

interface Toast {
  id: number
  text: string
  error: boolean
  action?: { title: string; run: () => void }
}

class Ui {
  sheet = $state.raw<Sheet | null>(null)
  menu = $state.raw<Menu | null>(null)
  question = $state.raw<Question | null>(null)
  toasts = $state.raw<Toast[]>([])
  /** The sidebar over the page, on a small screen. */
  drawer = $state(false)
  #next = 0

  open(sheet: Sheet) {
    this.menu = null
    this.drawer = false
    this.sheet = sheet
  }

  close() {
    this.sheet = null
  }

  /** A menu at the pointer, or under the element for clicks and the keyboard. */
  openMenu(event: MouseEvent, items: () => MenuItem[], title?: string) {
    event.preventDefault()
    event.stopPropagation()
    const element = event.currentTarget as HTMLElement
    const box = element.getBoundingClientRect()
    const atPointer = event.type === 'contextmenu' && (event.clientX > 0 || event.clientY > 0)
    this.menu = atPointer
      ? { x: event.clientX, y: event.clientY, anchor: null, items, title }
      : { x: box.left, y: box.bottom + 4, anchor: box, items, title }
  }

  confirm(title: string, text: string, confirm: string): Promise<boolean> {
    return new Promise((done) => {
      this.menu = null
      this.question = { title, text, confirm, danger: true, answer: (value) => done(value !== null) }
    })
  }

  prompt(title: string, value: string, confirm: string, text?: string): Promise<string | null> {
    return new Promise((done) => {
      this.menu = null
      this.question = { title, text, value, confirm, answer: (value) => done(value?.trim() || null) }
    })
  }

  answer(value: string | null) {
    const question = this.question
    this.question = null
    question?.answer(value)
  }

  toast(text: string, action?: Toast['action'], error = false) {
    const id = this.#next++
    this.toasts = [...this.toasts.slice(-2), { id, text, action, error }]
    setTimeout(() => this.dismiss(id), error ? 9000 : 5000)
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((toast) => toast.id !== id)
  }

  fail(error: unknown) {
    this.toast(error instanceof Error ? error.message : String(error), undefined, true)
  }
}

export const ui = new Ui()

/** Copies text. A page on plain HTTP, as on a home network, has no clipboard API, so there the old
 *  way does it. */
export async function copy(text: string) {
  try {
    if (navigator.clipboard) await navigator.clipboard.writeText(text)
    else {
      const area = document.createElement('textarea')
      const focused = document.activeElement as HTMLElement | null
      area.value = text
      area.style.position = 'fixed'
      area.style.opacity = '0'
      document.body.append(area)
      area.select()
      const copied = document.execCommand('copy')
      area.remove()
      focused?.focus()
      if (!copied) throw new Error()
    }
    ui.toast(text.length > 40 ? 'Copied' : `Copied ${text}`)
  } catch {
    ui.toast('The browser didn’t allow copying.', undefined, true)
  }
}
