import type { Tone } from '../../components/ui/classes'

import { isFinal } from '../sessions/sessionState'
/** Last event younger than this: the agent is working. */
export const WORKING_MAX_MS = 60_000
/** Last event younger than this (and older than WORKING_MAX_MS): silent. Older, with a running session: probably stuck. */
export const SILENT_MAX_MS = 5 * 60_000

export type Liveness = 'working' | 'silent' | 'stuck' | 'awaiting' | 'done' | 'failed' | 'queued' | 'idle' | 'unknown'

export const LIVENESS_LABEL: Record<Liveness, string> = {
  working: 'travaille',
  silent: 'silencieux',
  stuck: 'bloqué ?',
  awaiting: 'attend une réponse',
  done: 'terminé',
  failed: 'échec',
  queued: 'en file',
  idle: 'inactif',
  unknown: 'inconnu',
}

export const LIVENESS_TONE: Record<Liveness, Tone> = {
  working: 'ok',
  silent: 'warn',
  stuck: 'danger',
  awaiting: 'warn',
  done: 'muted',
  failed: 'danger',
  queued: 'muted',
  idle: 'muted',
  unknown: 'muted',
}

/** Liveness states that ask for a human look. */
export const NEEDS_ATTENTION: ReadonlySet<Liveness> = new Set<Liveness>(['stuck', 'awaiting', 'failed'])

export interface LivenessInput {
  /** `SessionRecord.status`: queued, running, done, failed, cancelled, orphaned. */
  status: string | undefined
  /** A question is pending (`pendingQuestion`) or the last event is an `AskUserQuestion`. */
  awaitingReply: boolean
  /** Epoch ms of the last stream event, if any. */
  lastEventAt: number | null
  /** Session start, fallback reference while no event arrived. */
  startedAt?: string | null | undefined
  now: number
}

/** Pure: how alive a session looks, from its status and the age of its last event. */
export function livenessOf({ status, awaitingReply, lastEventAt, startedAt, now }: LivenessInput): Liveness {
  if (status === undefined) return 'unknown'
  if (status === 'done') return 'done'
  if (status === 'queued') return 'queued'
  if (status === 'starting') return 'queued'
  if (status === 'idle') return 'idle'
  if (status === 'waiting_user') return 'awaiting'
  if (isFinal(status)) return 'failed'
  if (status !== 'running') return 'unknown'
  if (awaitingReply) return 'awaiting'
  const started = startedAt ? Date.parse(startedAt) : Number.NaN
  const reference = lastEventAt ?? (Number.isFinite(started) ? started : null)
  if (reference === null) return 'unknown'
  const age = now - reference
  if (age < WORKING_MAX_MS) return 'working'
  return age < SILENT_MAX_MS ? 'silent' : 'stuck'
}

/** « il y a 12 s », « il y a 3 min », « il y a 2 h ». */
export function agoLabel(at: number | null, now: number): string {
  if (at === null) return 'aucune'
  const seconds = Math.max(0, Math.round((now - at) / 1000))
  if (seconds < 60) return `il y a ${seconds} s`
  if (seconds < 3600) return `il y a ${Math.floor(seconds / 60)} min`
  return `il y a ${Math.floor(seconds / 3600)} h`
}
