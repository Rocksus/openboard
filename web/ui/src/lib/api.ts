// Calls to the server (web/server). A store call answers `{ok}` or `{error: {kind, message}}`.

export class ApiError extends Error {
  constructor(
    readonly kind: string,
    message: string,
  ) {
    super(message)
  }
}

export interface Call {
  method: string
  args?: unknown
}

type Answer = { ok: unknown } | { error: { kind: string; message: string } }

function unwrap(answer: Answer): unknown {
  if ('error' in answer) throw new ApiError(answer.error.kind, answer.error.message)
  return answer.ok
}

async function send(path: string, init?: RequestInit): Promise<unknown> {
  let response: Response
  try {
    response = await fetch(path, init)
  } catch {
    throw new ApiError('offline', 'The server can’t be reached.')
  }
  const text = await response.text()
  try {
    return JSON.parse(text)
  } catch {
    throw new ApiError('server', text.trim() || `The server answered ${response.status}.`)
  }
}

const json = (body: unknown, more?: RequestInit): RequestInit => ({
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify(body),
  ...more,
})

/** Any other route of the server's. */
export async function request<T>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', path: string, body?: unknown): Promise<T> {
  return unwrap((await send(path, body === undefined ? { method } : json(body, { method }))) as Answer) as T
}

export async function call<T>(method: string, args: unknown = {}, more?: RequestInit): Promise<T> {
  return unwrap((await send('/api/call', json({ method, args }, more))) as Answer) as T
}

/** Several reads in one round trip, answered in order. */
export async function batch(calls: Call[]): Promise<unknown[]> {
  return (await request<Answer[]>('POST', '/api/batch', calls)).map(unwrap)
}

export interface User {
  id: string
  name: string
  admin: boolean
}

/** `setup` says that there is no account at all yet. */
export const session = () => request<{ user: User | null; setup: boolean }>('GET', '/api/session')
export const logout = () => request<null>('POST', '/api/logout')

/** With `log`, the file goes to that entry of the task's log. */
export async function upload<T>(taskId: string, file: Blob, filename: string, log?: string): Promise<T> {
  const query = new URLSearchParams(log ? { filename, log } : { filename })
  return unwrap((await send(`/api/tasks/${taskId}/attachments?${query}`, { method: 'POST', body: file })) as Answer) as T
}

export const attachmentUrl = (attachment: { task_id: string; id: string }) =>
  `/api/tasks/${attachment.task_id}/attachments/${attachment.id}`

/** Whether a file can be shown in an `<img>`. An SVG is only ever downloaded (web/server/src/files.rs). */
export const isPicture = (attachment: { mime_type: string }) =>
  attachment.mime_type.startsWith('image/') && attachment.mime_type !== 'image/svg+xml'

export interface Backups {
  folder: string
  count: number
  last: number | null
}


/** Calls `changed` now and after every change on the server, reconnecting by itself. */
export function listen(changed: () => void, connected: (on: boolean) => void): () => void {
  const source = new EventSource('/api/events')
  source.addEventListener('change', changed)
  source.onopen = () => connected(true)
  source.onerror = () => connected(false)
  return () => source.close()
}
