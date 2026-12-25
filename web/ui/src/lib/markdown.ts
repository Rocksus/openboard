// Notes to HTML. Agents and imports write notes too, so nothing unsanitized reaches the page.

import DOMPurify from 'dompurify'
import { Marked } from 'marked'

const marked = new Marked({ gfm: true, breaks: true })

const CHECKBOX = /^(\s*(?:>\s*)*(?:[-*+]|\d+[.)])\s+\[)([ xX])(\](?=\s|$))/

/** Note images name a file the way every app does: `attachments/<storage key>`. */
const NOTE_IMAGE = /^attachments\/([0-9a-f]{32}(?:\.[0-9a-z]{1,16})?)$/

export function render(notes: string, image: (storageKey: string) => string | null): string {
  const html = marked.parse(notes, { async: false })
  const body = DOMPurify.sanitize(html, {
    RETURN_DOM: true,
    FORBID_TAGS: ['style', 'form', 'button', 'textarea', 'select', 'video', 'audio'],
    FORBID_ATTR: ['style', 'id', 'name'],
    ALLOW_DATA_ATTR: false,
  })!
  // Of the classes only a code block's language counts; the rest could dress up as parts of the app.
  for (const element of body.querySelectorAll('[class]')) {
    const language = element.tagName === 'CODE' ? /^language-([\w+#.-]+)$/.exec(element.className)?.[1] : undefined
    element.removeAttribute('class')
    if (language) element.setAttribute('data-language', language)
  }
  for (const block of body.querySelectorAll('pre')) {
    const copy = document.createElement('button')
    copy.type = 'button'
    copy.dataset.copy = ''
    copy.textContent = 'Copy'
    block.append(copy)
  }
  let box = 0
  for (const input of body.querySelectorAll('input')) {
    if (input.type !== 'checkbox') {
      input.remove()
      continue
    }
    input.disabled = false
    input.dataset.box = String(box++)
    input.setAttribute('aria-label', input.parentElement?.textContent?.trim() || 'Checklist item')
    input.closest('li')?.classList.add('check')
  }
  for (const link of body.querySelectorAll('a')) {
    link.target = '_blank'
    link.rel = 'noopener noreferrer'
  }
  for (const element of body.querySelectorAll('img')) {
    const key = NOTE_IMAGE.exec(element.getAttribute('src') ?? '')?.[1]
    const source = key ? image(key) : null
    if (source) {
      element.src = source
      continue
    }
    // Loading a picture from elsewhere would tell its server that the note was opened.
    const text = document.createElement('span')
    text.textContent = `[image: ${element.alt || element.getAttribute('src') || ''}]`
    element.replaceWith(text)
  }
  return body.innerHTML
}

/** Turns the nth checkbox (as `render` numbers them) in the text. Fenced code has none. */
export function toggleBox(notes: string, index: number): string {
  let fence: string | null = null
  let box = 0
  return notes
    .split('\n')
    .map((line) => {
      const mark = /^\s*(?:>\s*)*(`{3,}|~{3,})/.exec(line)?.[1]
      if (mark) {
        if (fence === null) fence = mark
        else if (mark[0] === fence[0] && mark.length >= fence.length) fence = null
        return line
      }
      if (fence !== null || !CHECKBOX.test(line) || box++ !== index) return line
      return line.replace(CHECKBOX, (_, before: string, on: string, after: string) => before + (on === ' ' ? 'x' : ' ') + after)
    })
    .join('\n')
}

/** Wraps the selection in `mark`, or takes it off again. */
export function wrap(text: string, start: number, end: number, mark: string) {
  const inside = text.slice(start, end)
  const n = mark.length
  if (text.slice(start - n, start) === mark && text.slice(end, end + n) === mark) {
    return { text: text.slice(0, start - n) + inside + text.slice(end + n), start: start - n, end: end - n }
  }
  return { text: text.slice(0, start) + mark + inside + mark + text.slice(end), start: start + n, end: end + n }
}

/** What Return adds after a list line: the next marker, or null to end the list on an empty item. */
export function continueList(line: string): string | null | undefined {
  const match = /^(\s*(?:>\s*)*)([-*+]|(\d+)([.)]))(\s+)(\[[ xX]\]\s+)?(.*)$/.exec(line)
  if (!match) return undefined
  const [, indent, marker, number, dot, space, check, rest] = match
  if (!rest) return null
  return `${indent}${number ? Number(number) + 1 + dot! : marker}${space}${check ? '[ ] ' : ''}`
}
