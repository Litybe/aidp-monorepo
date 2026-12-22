import { authFetch } from './auth'
import { useMutation } from '@tanstack/react-query'
import { apiBase } from './base'
import { ApiError } from './client'
import type { ApiErrorBody } from './types'

const JSON_TYPE = 'application/json'

/** Called with the path of every successful POST; `main.tsx` plugs the targeted cache refresh in. */
let actionListener: ((path: string) => void) | null = null

export function setActionListener(listener: ((path: string) => void) | null): void {
  actionListener = listener
}

/** A route the daemon does not have yet (C11): the UI shows "bientôt disponible", never an error. */
export function isNotFound(error: unknown): boolean {
  return error instanceof ApiError && error.kind === 'http' && (error.status === 404 || error.status === 405)
}

async function toError(response: Response): Promise<ApiError> {
  const isJson = (response.headers.get('content-type') ?? '').includes(JSON_TYPE)
  if (!isJson) {
    if (response.status >= 500) return new ApiError('unreachable', 'daemon injoignable', response.status)
    return new ApiError('http', `HTTP ${response.status}`, response.status)
  }
  const body = (await response.json().catch(() => null)) as ApiErrorBody | null
  return new ApiError('http', body?.error ?? `HTTP ${response.status}`, response.status, body?.code ?? null)
}

/** `POST /api<path>` with an optional JSON body. The answer may be empty. */
export function apiPost<T = unknown>(path: string, body?: unknown): Promise<T> {
  return apiSend<T>('POST', path, body)
}

/** `PUT /api<path>` with a JSON body (replaces a resource). */
export function apiPut<T = unknown>(path: string, body: unknown): Promise<T> {
  return apiSend<T>('PUT', path, body)
}

async function apiSend<T>(method: 'POST' | 'PUT', path: string, body?: unknown): Promise<T> {
  let response: Response
  try {
    response = await authFetch(`${apiBase()}${path}`, {
      method,
      headers: { Accept: JSON_TYPE, ...(body === undefined ? {} : { 'Content-Type': JSON_TYPE }) },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    })
  } catch {
    throw new ApiError('unreachable', 'daemon injoignable')
  }
  if (!response.ok) throw await toError(response)
  actionListener?.(path)
  const text = await response.text()
  if (text.length === 0) return undefined as T
  try {
    return JSON.parse(text) as T
  } catch {
    return undefined as T
  }
}

/** `GET /api<path>` as text (Markdown artefacts). */
export async function apiGetText(path: string, signal?: AbortSignal): Promise<string> {
  let response: Response
  try {
    response = await authFetch(`${apiBase()}${path}`, signal ? { signal } : {})
  } catch (error) {
    if (error instanceof DOMException && error.name === 'AbortError') throw error
    throw new ApiError('unreachable', 'daemon injoignable')
  }
  if (!response.ok) throw await toError(response)
  return response.text()
}

/** URL of a file of a run, for `<img src>`. Each segment is encoded, the slashes stay. */
export function runFileUrl(runId: string, path: string): string {
  const encoded = path.split('/').map(encodeURIComponent).join('/')
  return `${apiBase()}/runs/${encodeURIComponent(runId)}/files/${encoded}`
}

/** URL of a local image a session cites (`GET /api/sessions/:id/files?path=`), for `<img src>`. */
export function sessionFileUrl(sessionId: string, path: string, opts?: { download?: boolean }): string {
  return `${apiBase()}/sessions/${encodeURIComponent(sessionId)}/files?path=${encodeURIComponent(path)}${opts?.download ? '&download=1' : ''}`
}

/** Downloads an authenticated URL (the Bearer header rules out a plain `<a href>`). */
export async function downloadAuthUrl(url: string, filename: string): Promise<void> {
  const res = await authFetch(url)
  if (!res.ok) return
  const objectUrl = URL.createObjectURL(await res.blob())
  const link = document.createElement('a')
  link.href = objectUrl
  link.download = filename
  link.click()
  window.setTimeout(() => URL.revokeObjectURL(objectUrl), 0)
}

export interface ActionFeedback {
  pending: boolean
  /** Message of a failed action. */
  error: string | null
  /** Machine code of the refusal (`ApiError.code`), when the daemon gave one. */
  code: string | null
  /** The route is not in the daemon yet. */
  soon: boolean
  done: boolean
}

/** One daemon action: `run()` posts, `feedback` says what happened. No retry, no cache. */
export function useApiAction<V = void>(send: (variables: V) => Promise<unknown>) {
  const mutation = useMutation({ mutationFn: send, retry: false })
  const feedback: ActionFeedback = {
    pending: mutation.isPending,
    error: mutation.error && !isNotFound(mutation.error) ? mutation.error.message : null,
    code: mutation.error instanceof ApiError && !isNotFound(mutation.error) ? mutation.error.code : null,
    soon: isNotFound(mutation.error),
    done: mutation.isSuccess,
  }
  return { run: mutation.mutate, reset: mutation.reset, feedback }
}

const seg = encodeURIComponent

/** The POST routes of the pages, in one place. */
export const routes = {
  ticketStart: (key: string) => `/tickets/${seg(key)}/start`,
  ticketCancel: (key: string) => `/tickets/${seg(key)}/cancel`,
  ticketStatus: (key: string) => `/tickets/${seg(key)}/status`,
  ticketForce: (key: string) => `/tickets/${seg(key)}/force`,
  ticketComplexity: (key: string) => `/tickets/${seg(key)}/complexity`,
  ticketLinks: (key: string) => `/tickets/${seg(key)}/links`,
  ticketsSync: '/tickets/sync?source=github',
  flowPause: (key: string) => `/flows/${seg(key)}/pause`,
  flowResume: (key: string) => `/flows/${seg(key)}/resume`,
  flowAbort: (key: string) => `/flows/${seg(key)}/abort`,
  flowManual: (key: string) => `/flows/${seg(key)}/manual`,
  step: (key: string, stepId: string, verb: 'retry' | 'skip' | 'approve' | 'reject') =>
    `/flows/${seg(key)}/steps/${seg(stepId)}/${verb}`,
  dispatcher: (verb: 'pause' | 'resume') => `/dispatcher/${verb}`,
  dispatcherTick: '/dispatcher/tick',
  prUpdateBranch: '/prs/update-branch',
  queuePromote: (id: string) => `/queue/${seg(id)}/promote`,
  sessionReply: (id: string) => `/sessions/${seg(id)}/reply`,
  sessionResume: (id: string) => `/sessions/${seg(id)}/resume`,
  sessionInterrupt: (id: string) => `/sessions/${seg(id)}/interrupt`,
  sessionTakeOver: (id: string) => `/sessions/${seg(id)}/take-over`,
  sessionHandBack: (id: string) => `/sessions/${seg(id)}/hand-back`,
  sessionCancel: (id: string) => `/sessions/${seg(id)}/cancel`,
  sessionFork: (id: string) => `/sessions/${seg(id)}/fork`,
  sessionMode: (id: string) => `/sessions/${seg(id)}/mode`,
  sessionModel: (id: string) => `/sessions/${seg(id)}/model`,
  sessionUpload: (id: string) => `/sessions/${seg(id)}/files`,
  subagentTranscript: (id: string, path: string) => `/sessions/${seg(id)}/subagent-transcript?path=${seg(path)}`,
  sessionRewind: (id: string) => `/sessions/${seg(id)}/rewind`,
  worktreeCreate: '/worktrees/create',
  modelUpdateDecide: '/inbox/model-update/decide',
}

/** True when a human step answers `ok` / `ko` (game-art fix_approval): it then decides through `verdict`. */
export function takesVerdict(choices: readonly string[] | null | undefined): boolean {
  return !!choices && choices.includes('ok') && choices.includes('ko')
}

/**
 * The POST that answers a human step: `verdict {ok}` for an ok / ko step, `approve` / `reject` otherwise.
 * The daemon refuses `approve` on an ok / ko step (`approve` is not a choice of step ...).
 */
export function gateDecision(
  key: string,
  stepId: string,
  yes: boolean,
  choices: readonly string[] | null | undefined,
): { path: string; body?: { ok: boolean } } {
  if (takesVerdict(choices)) return { path: `/flows/${seg(key)}/steps/${seg(stepId)}/verdict`, body: { ok: yes } }
  return { path: routes.step(key, stepId, yes ? 'approve' : 'reject') }
}

/** The choices of the latest inbox item of `stepId` in a flow. */
export function stepChoices(
  inbox: readonly { step: string; choices?: string[] }[] | null | undefined,
  stepId: string,
): string[] | undefined {
  return [...(inbox ?? [])].reverse().find((item) => item.step === stepId)?.choices
}
