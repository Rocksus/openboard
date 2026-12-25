import { describe, expect, it } from 'vitest'
import { dropIndex, inRow, matches, moved, noFilter, rowChange, shown, swimRows } from './board'
import { ago, dayFromToday, dueText, parseDay } from './dates'
import { continueList, render, toggleBox, wrap } from './markdown'
import { themeVariables } from './theme'
import type { Label, Lane, Task } from './types'

const lane = (id: string, status: Lane['status'] = 'todo'): Lane => ({ id, project_id: 'p', name: id, status, sort_order: 0 })
const task = (id: string, lane_id: string, more: Partial<Task> = {}): Task => ({
  id, lane_id, project_id: 'p', number: 1, title: id, notes: '', status: 'todo', priority: 'none', due_date: null,
  sort_order: 0, created_at: 0, completed_at: null, commit_id: null, commit_date: null, label_ids: [], kind: 'task',
  cycle_id: null, module_id: null, archived_at: null, agent: '', agent_session: '', ...more,
})

describe('board', () => {
  const tasks = [task('a', 'x'), task('hidden', 'x', { kind: 'bug' }), task('b', 'x'), task('last', 'x', { kind: 'bug' }), task('c', 'y')]
  const visible = ['a', 'b']

  it('counts a drop in the whole lane, hidden cards included', () => {
    expect(dropIndex(tasks, 'x', 'c', 'a', visible)).toBe(0)
    expect(dropIndex(tasks, 'x', 'c', 'b', visible)).toBe(2)
    // After the last visible card, not after the hidden one behind it.
    expect(dropIndex(tasks, 'x', 'c', null, visible)).toBe(3)
    // Nothing visible: the end.
    expect(dropIndex(tasks, 'x', 'c', null, [])).toBe(4)
  })

  it('counts without the moved card inside its own lane', () => {
    expect(dropIndex(tasks, 'x', 'a', null, visible)).toBe(2)
    expect(dropIndex(tasks, 'x', 'b', 'a', visible)).toBe(0)
  })

  it('shows the move the server will make', () => {
    const order = (list: Task[], id: string) => list.filter((t) => t.lane_id === id).map((t) => t.id)
    const after = moved(tasks, 'c', lane('x', 'doing'), 2)
    expect(order(after, 'x')).toEqual(['a', 'hidden', 'c', 'b', 'last'])
    expect(after.find((t) => t.id === 'c')?.status).toBe('doing')
    expect(order(moved(tasks, 'a', lane('x'), 3), 'x')).toEqual(['hidden', 'b', 'last', 'a'])
    expect(order(moved(tasks, 'a', lane('z'), 0), 'z')).toEqual(['a'])
  })

  it('filters by every kind of filter at once, labels by any', () => {
    const t = task('t', 'x', { kind: 'bug', priority: 'high', label_ids: ['l1', 'l2'], module_id: 'm' })
    expect(matches(noFilter(), t)).toBe(true)
    expect(matches({ kinds: ['bug'], priorities: ['high'], labels: ['l2', 'l9'], module: 'm' }, t)).toBe(true)
    expect(matches({ ...noFilter(), labels: ['l9'] }, t)).toBe(false)
    expect(matches({ ...noFilter(), module: 'other' }, t)).toBe(false)
  })

  it('hides old finished tasks only in done lanes', () => {
    const now = 100 * 86_400_000
    const old = { completed_at: now - 8 * 86_400_000 }
    const list = [task('old', 'd', old), task('new', 'd', { completed_at: now }), task('unknown', 'd')]
    const ids = (days: number, status: Lane['status']) => shown(list, lane('d', status), noFilter(), days, now).map((t) => t.id)
    expect(ids(7, 'done')).toEqual(['new', 'unknown'])
    expect(ids(0, 'done')).toHaveLength(3)
    expect(ids(7, 'doing')).toHaveLength(3)
  })

  it('replaces only the label a card was dragged from', () => {
    const label = (id: string): Label => ({ id, project_id: 'p', name: id, color: 'red', sort_order: 0 })
    const [a, b, none] = swimRows('label', [], [label('a'), label('b')]) as [never, never, never]
    expect(rowChange(a, a)).toBeNull()
    expect(rowChange(a, b)).toEqual({ by: 'label', from: 'a', to: 'b' })
    expect(rowChange(a, none)).toEqual({ by: 'label', from: 'a', to: null })
    expect(inRow(task('t', 'x', { label_ids: ['b'] }), { by: 'label', from: null, to: 'b' })).toBe(true)
    expect(inRow(task('t', 'x'), { by: 'label', from: null, to: null })).toBe(true)
  })
})

describe('dates', () => {
  const now = new Date(2026, 11, 31, 23, 30)
  it('works in local calendar days, across the year', () => {
    expect(dayFromToday(0, now)).toBe('2026-12-31')
    expect(dayFromToday(1, now)).toBe('2027-01-01')
    expect(dueText('2026-12-31', now)).toBe('Today')
    expect(dueText('2027-01-01', now)).toBe('Tomorrow')
    expect(dueText('2026-11-27', now)).toBe('Nov 27')
    expect(dueText('2027-02-03', now)).toBe('Feb 3, 2027')
  })
  it('refuses days that do not exist', () => {
    expect(parseDay('2026-02-30')).toBeNull()
    expect(dueText('soon', now)).toBe('soon')
  })
  it('says how long ago', () => {
    expect([30_000, 5 * 60_000, 3 * 3_600_000, 2 * 86_400_000].map((d) => ago(0, d))).toEqual(['just now', '5 min ago', '3 h ago', '2 d ago'])
  })
})

describe('markdown', () => {
  const none = () => null
  it('keeps scripts, handlers, and remote images out', () => {
    const html = render(
      '<img src=x onerror=alert(1)><script>alert(1)</script>[a](javascript:alert(1))\n\n![pixel](https://evil.example/p.png)\n\n<b onclick="x()">hi</b>',
      none,
    )
    expect(html).not.toMatch(/onerror|<script|javascript:|onclick|<img/)
    expect(html).toContain('[image: pixel]')
  })
  it('keeps a code block’s language and no other class', () => {
    const html = render('<p class="sheet">a</p>\n\n```rust\nfn main() {}\n```', none)
    expect(html).toContain('data-language="rust"')
    expect(html).not.toContain('class=')
  })
  it('shows note images that belong to the task', () => {
    const key = `${'a'.repeat(32)}.png`
    const url = (k: string) => (k === key ? '/file' : null)
    expect(render(`![p](attachments/${key})`, url)).toContain('src="/file"')
    expect(render('![p](attachments/../secret)', url)).not.toContain('<img')
  })
  it('toggles the box that was clicked, skipping code', () => {
    const notes = '- [ ] one\n```\n- [ ] code\n```\n1. [x] two\n> - [ ] three\n- [y] no'
    expect(render(notes, none).match(/data-box/g)).toHaveLength(3)
    expect(toggleBox(notes, 0)).toContain('- [x] one')
    expect(toggleBox(notes, 1)).toContain('1. [ ] two')
    expect(toggleBox(notes, 2)).toContain('> - [x] three')
    expect(toggleBox(notes, 2)).toContain('- [ ] code')
    expect(toggleBox(notes, 9)).toBe(notes)
  })
  it('wraps and unwraps', () => {
    const on = wrap('a word', 2, 6, '**')
    expect(on.text).toBe('a **word**')
    expect(wrap(on.text, on.start, on.end, '**').text).toBe('a word')
  })
  it('continues lists and ends them', () => {
    expect(continueList('  - [x] done')).toBe('  - [ ] ')
    expect(continueList('9. nine')).toBe('10. ')
    expect(continueList('- ')).toBeNull()
    expect(continueList('plain')).toBeUndefined()
  })
})

describe('theme', () => {
  const theme = { theme_colors: ['#FF0000'], color: 'blue', theme_mode: 'dark' as const, theme_intensity: 100, theme_grain: 0 }
  it('lets the sidebar stay dark on a light page', () => {
    const vars = themeVariables(theme, false, 'blue')
    expect([vars['--side-text'], vars['--text'], vars['--accent']]).toEqual(['#F5F5F7', '#1D1D1F', '#007AFF'])
  })
  it('is plain gray without a project', () => {
    expect(themeVariables(null, false, 'blue')['--window']).toBe('linear-gradient(135deg, rgb(246 246 246), rgb(246 246 246), rgb(246 246 246))')
  })
})
