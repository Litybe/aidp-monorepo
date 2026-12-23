import { authFetch } from './auth'
import { apiBase } from './base'
import type { SaveFlags } from './types/budget'

/**
 * `unreachable`: no answer from the daemon (network error, or a non-JSON 5xx from the dev proxy).
 * `http`: the daemon answered with an error. `parse`: the daemon answered something unreadable.
 */
export type ApiErrorKind = 'unreachable' | 'http' | 'parse'

export class ApiError extends Error {
  readonly kind: ApiErrorKind
  readonly status: number | null
  readonly code: string | null

  constructor(kind: ApiErrorKind, message: string, status: number | null = null, code: string | null = null) {
    super(message)
    this.name = 'ApiError'
    this.kind = kind
    this.status = status
    this.code = code
  }
}

export function isUnreachable(error: unknown): boolean {
  return error instanceof ApiError && error.kind === 'unreachable'
}

const JSON_TYPE = 'application/json'

function isJson(response: Response): boolean {
  return (response.headers.get('content-type') ?? '').includes(JSON_TYPE)
}

/** One validation problem the daemon reports for a field (`path` like `rules.0.match.label`). */
export interface FieldError {
  path: string
  message: string
}

/** A `400` whose body lists the problems field by field; `general` holds what names no field. */
export class ApiValidationError extends ApiError {
  readonly fields: FieldError[]
  readonly general: string[]

  constructor(message: string, fields: FieldError[], general: string[], code: string | null = null) {
    super('http', message, 400, code ?? 'validation')
    this.name = 'ApiValidationError'
    this.fields = fields
    this.general = general
  }

  /** Messages by normalised path. */
  byPath(): Map<string, string[]> {
    const map = new Map<string, string[]>()
    for (const { path, message } of this.fields) {
      const list = map.get(path) ?? []
      list.push(message)
      map.set(path, list)
    }
    return map
  }
}

/** `rules[0].match` and `rules.0.match` both become `rules.0.match`; a leading `/` or `$.` goes. */
export function normalizePath(path: string): string {
  return path
    .replace(/^\$\.?/, '')
    .replace(/\[(\d+)\]/g, '.$1')
    .replace(/\//g, '.')
    .replace(/^\./, '')
}

function pushEntry(entry: unknown, fields: FieldError[], general: string[]): void {
  if (typeof entry === 'string') {
    general.push(entry)
    return
  }
  if (typeof entry !== 'object' || entry === null) return
  const record = entry as Record<string, unknown>
  const message = typeof record['message'] === 'string' ? record['message'] : typeof record['error'] === 'string' ? record['error'] : null
  if (message === null) return
  const path = [record['field'], record['path'], record['pointer'], record['key']].find((value) => typeof value === 'string' && value !== '')
  if (typeof path === 'string') fields.push({ path: normalizePath(path), message })
  else general.push(message)
}

/** Reads `errors` as a list of `{field|path, message}`, a list of strings, or a `{ field: message }` map. */
export function parseValidationBody(body: unknown): { fields: FieldError[]; general: string[]; message: string } {
  const fields: FieldError[] = []
  const general: string[] = []
  let message = 'validation refusée'
  if (typeof body === 'object' && body !== null) {
    const record = body as Record<string, unknown>
    if (typeof record['error'] === 'string') message = record['error']
    const list = record['errors'] ?? record['details'] ?? record['issues']
    if (Array.isArray(list)) {
      for (const entry of list) pushEntry(entry, fields, general)
    } else if (typeof list === 'object' && list !== null) {
      for (const [path, value] of Object.entries(list)) {
        const messages: unknown[] = Array.isArray(value) ? value : [value]
        for (const text of messages) if (typeof text === 'string') fields.push({ path: normalizePath(path), message: text })
      }
    }
  }
  return { fields, general, message }
}

/** `{ error: "msg", code }` (the daemon's shape) or `{ error: { code, message } }`. */
function errorFields(body: unknown, status: number): { message: string; code: string | null } {
  const fallback = `HTTP ${status}`
  if (typeof body !== 'object' || body === null) return { message: fallback, code: null }
  const record = body as { error?: unknown; code?: unknown }
  const topCode = typeof record.code === 'string' ? record.code : null
  if (typeof record.error === 'string') return { message: record.error, code: topCode }
  if (typeof record.error === 'object' && record.error !== null) {
    const nested = record.error as { message?: unknown; code?: unknown }
    return {
      message: typeof nested.message === 'string' ? nested.message : fallback,
      code: typeof nested.code === 'string' ? nested.code : topCode,
    }
  }
  return { message: fallback, code: topCode }
}

/** One request to `/api<path>`; a refusal becomes an {@link ApiError}, a `400` an {@link ApiValidationError} when sending. */
async function request(path: string, init: RequestInit): Promise<Response> {
  let response: Response
  try {
    response = await authFetch(`${apiBase()}${path}`, init)
  } catch (error) {
    if (error instanceof DOMException && error.name === 'AbortError') throw error
    throw new ApiError('unreachable', 'daemon injoignable')
  }
  if (response.ok) return response
  const { status } = response
  if (!isJson(response) && status >= 500) throw new ApiError('unreachable', 'daemon injoignable', status)
  const body: unknown = isJson(response) ? await response.json().catch(() => null) : null
  const { message, code } = errorFields(body, status)
  if (status === 400 && init.method) {
    const { fields, general } = parseValidationBody(body)
    throw new ApiValidationError(message, fields, general, code)
  }
  throw new ApiError('http', message, status, code)
}

/** `GET /api<path>`, typed. Throws an {@link ApiError}; never retries itself (TanStack Query does, bounded). */
export async function apiGet<T>(path: string, signal?: AbortSignal): Promise<T> {
  const response = await request(path, { headers: { Accept: JSON_TYPE }, ...(signal ? { signal } : {}) })
  try {
    return (await response.json()) as T
  } catch {
    throw new ApiError('parse', 'réponse illisible', response.status)
  }
}

/** `GET /api<path>` as text (Markdown artefacts). */
export async function apiGetText(path: string, signal?: AbortSignal): Promise<string> {
  return (await request(path, signal ? { signal } : {})).text()
}

export type SendMethod = 'POST' | 'PUT' | 'PATCH' | 'DELETE'

/** Called with the path of every successful send; `main.tsx` plugs the targeted cache refresh in. */
let sendListener: ((path: string) => void) | null = null

export function setSendListener(listener: ((path: string) => void) | null): void {
  sendListener = listener
}

/** Sends an optional JSON body to `/api<path>`, then refreshes what the path names. The answer may be empty. */
export async function apiSend<T = unknown>(method: SendMethod, path: string, body?: unknown): Promise<T> {
  const response = await request(path, {
    method,
    headers: { Accept: JSON_TYPE, ...(body === undefined ? {} : { 'Content-Type': JSON_TYPE }) },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  })
  sendListener?.(path)
  const text = await response.text()
  if (text === '') return undefined as T
  try {
    return JSON.parse(text) as T
  } catch {
    if (isJson(response)) throw new ApiError('parse', 'réponse illisible', response.status)
    return undefined as T
  }
}

export const apiPost = <T = unknown>(path: string, body?: unknown): Promise<T> => apiSend<T>('POST', path, body)
export const apiPut = <T = unknown>(path: string, body: unknown): Promise<T> => apiSend<T>('PUT', path, body)

/** The daemon does not have this route yet (`404`, or `405` when it knows another method): the page shows « bientôt disponible », never an error. */
export function isMissing(error: unknown): boolean {
  return error instanceof ApiError && error.kind === 'http' && (error.status === 404 || error.status === 405)
}

/** Like {@link isMissing}, plus `400` (an unknown `groupBy` value the daemon does not know yet). */
export function isUnsupported(error: unknown): boolean {
  return isMissing(error) || (error instanceof ApiError && error.kind === 'http' && error.status === 400)
}

/** `retry` of an optional feature: a missing route is final, anything else follows the default bounds. */
export function retryOptional(failures: number, error: unknown): boolean {
  if (error instanceof ApiError && (error.kind === 'unreachable' || isUnsupported(error))) return false
  return failures < 2
}

/** Daemon errors for one field, whether the path reads `night_mode` or `budget.night_mode`. */
export function fieldErrors(error: unknown, field: string): string[] {
  if (!(error instanceof ApiValidationError)) return []
  const out: string[] = []
  for (const [path, messages] of error.byPath()) if (path === field || path.endsWith(`.${field}`)) out.push(...messages)
  return out
}

/** A `PUT /api/settings/*` reply without its `reloadRequired` and `changed` flags: the shape of the `GET`. */
export function withoutSaveFlags<T extends object>(reply: T): T {
  const settings: Partial<T & SaveFlags> = { ...reply }
  delete settings.reloadRequired
  delete settings.changed
  return settings as T
}
