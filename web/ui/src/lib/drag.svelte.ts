// Dragging cards. Pointer events, not the browser's drag and drop: that has no touch and draws its own
// picture. A mouse drags after a few pixels; a finger after a short hold, so a swipe still scrolls.

import { app, type DropTarget } from './app.svelte'
import type { SwimRow } from './board'
import type { Task } from './types'

const MOUSE_SLOP = 5
const TOUCH_SLOP = 10
const TOUCH_HOLD = 280
const EDGE = 56

class Drag {
  task = $state.raw<Task | null>(null)
  target = $state.raw<DropTarget | null>(null)
  x = $state(0)
  y = $state(0)
  width = $state(0)
}

export const drag = new Drag()

export function press(event: PointerEvent, task: Task, row: SwimRow | null) {
  if (event.button !== 0 || !event.isPrimary || drag.task) return
  const card = event.currentTarget as HTMLElement
  const box = card.getBoundingClientRect()
  const touch = event.pointerType !== 'mouse'
  const start = { x: event.clientX, y: event.clientY }
  let pointer = start
  let frame = 0
  const listeners = new AbortController()
  const on = { signal: listeners.signal }
  const hold = touch ? setTimeout(begin, TOUCH_HOLD) : undefined

  function begin() {
    drag.task = task
    drag.width = box.width
    app.hold()
    move()
    frame = requestAnimationFrame(scroll)
  }

  function move() {
    drag.x = pointer.x - (start.x - box.left)
    drag.y = pointer.y - (start.y - box.top)
    drag.target = find(pointer.x, pointer.y, task.id)
  }

  function end(drop: boolean) {
    clearTimeout(hold)
    cancelAnimationFrame(frame)
    listeners.abort()
    if (!drag.task) return
    const target = drag.target
    drag.task = null
    drag.target = null
    // The release also clicks the card under it, which would open it.
    const swallow = (click: MouseEvent) => {
      click.stopPropagation()
      click.preventDefault()
    }
    addEventListener('click', swallow, { capture: true, once: true })
    setTimeout(() => removeEventListener('click', swallow, { capture: true }), 50)
    // The move is sent before the reload that waited, so that one can't show the old place.
    if (drop && target) void app.drop(task, row, target)
    app.letGo()
  }

  /** Near an edge the board and the lane under the pointer scroll. */
  function scroll() {
    const under = document.elementFromPoint(pointer.x, pointer.y)
    for (const [selector, axis] of [['[data-scroll-x]', 'x'], ['[data-scroll-y]', 'y']] as const) {
      const area = under?.closest<HTMLElement>(selector)
      if (!area) continue
      const edges = area.getBoundingClientRect()
      const [at, low, high] = axis === 'x' ? [pointer.x, edges.left, edges.right] : [pointer.y, edges.top, edges.bottom]
      const by = at < low + EDGE ? (at - low - EDGE) / 5 : at > high - EDGE ? (at - high + EDGE) / 5 : 0
      if (by !== 0) area.scrollBy(axis === 'x' ? { left: by } : { top: by })
    }
    drag.target = find(pointer.x, pointer.y, task.id)
    frame = requestAnimationFrame(scroll)
  }

  addEventListener(
    'pointermove',
    (event) => {
      if (event.pointerId !== undefined && !event.isPrimary) return
      pointer = { x: event.clientX, y: event.clientY }
      if (drag.task) return move()
      const distance = Math.hypot(pointer.x - start.x, pointer.y - start.y)
      if (!touch && distance > MOUSE_SLOP) begin()
      else if (touch && distance > TOUCH_SLOP) end(false)
    },
    on,
  )
  addEventListener('pointerup', () => end(true), on)
  addEventListener('pointercancel', () => end(false), on)
  addEventListener('blur', () => end(false), on)
  addEventListener(
    'keydown',
    (event) => {
      if (event.key !== 'Escape' || !drag.task) return
      event.stopPropagation()
      end(false)
    },
    { ...on, capture: true },
  )
  // Without this the browser takes a held finger's move as a scroll and cancels the pointer.
  addEventListener('touchmove', (event) => drag.task && event.preventDefault(), { ...on, passive: false })
}

/** The place under the pointer: a cell, and the first card in it whose middle is lower. */
function find(x: number, y: number, moved: string): DropTarget | null {
  const cell = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-cell]')
  if (!cell) return null
  let before: string | null = null
  for (const card of cell.querySelectorAll<HTMLElement>('[data-card]')) {
    const box = card.getBoundingClientRect()
    if (card.dataset.card !== moved && box.top + box.height / 2 > y) {
      before = card.dataset.card!
      break
    }
  }
  return { laneId: cell.dataset.cell!, rowKey: cell.dataset.row || null, before }
}
