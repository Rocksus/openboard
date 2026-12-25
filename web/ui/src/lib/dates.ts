// Due dates are calendar days, `YYYY-MM-DD`, compared as text and never through UTC.

const two = (n: number) => String(n).padStart(2, '0')

const dayOf = (date: Date) => `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`

export function dayFromToday(days: number, now = new Date()): string {
  return dayOf(new Date(now.getFullYear(), now.getMonth(), now.getDate() + days))
}

export function parseDay(day: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(day)
  if (!match) return null
  const date = new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3]))
  return dayOf(date) === day ? date : null
}

/** "Today", "Tomorrow", "Nov 27", with the year when it isn't this one. */
export function dueText(day: string, now = new Date()): string {
  if (day === dayFromToday(0, now)) return 'Today'
  if (day === dayFromToday(1, now)) return 'Tomorrow'
  if (day === dayFromToday(-1, now)) return 'Yesterday'
  const date = parseDay(day)
  if (!date) return day
  const year = date.getFullYear() === now.getFullYear() ? undefined : 'numeric'
  return date.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year })
}

export const stamp = (millis: number) =>
  new Date(millis).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' })

export function ago(millis: number, now = Date.now()): string {
  const minutes = Math.floor((now - millis) / 60_000)
  if (minutes < 1) return 'just now'
  if (minutes < 60) return `${minutes} min ago`
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)} h ago`
  if (minutes < 7 * 24 * 60) return `${Math.floor(minutes / (24 * 60))} d ago`
  return new Date(millis).toLocaleDateString('en-US', { dateStyle: 'medium' })
}

export function greeting(now = new Date()): string {
  const hour = now.getHours()
  if (hour >= 5 && hour < 12) return 'Good morning'
  return hour >= 12 && hour < 18 ? 'Good afternoon' : 'Good evening'
}
