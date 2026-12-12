import type { SessionInfo } from '../../api/types'
import type { Liveness } from '../issue/liveness'
import { isLive } from '../sessions/sessionState'

/** Ended sessions stay listed this long. */
export const ENDED_WINDOW_MS = 30 * 60_000

export type AgentGroup = 'needs' | 'quiet' | 'ended'

export const AGENT_GROUPS: readonly { id: AgentGroup; title: string }[] = [
  { id: 'needs', title: 'À traiter' },
  { id: 'quiet', title: 'En cours' },
  { id: 'ended', title: 'Terminées (30 min)' },
]

export function groupOf(live: Liveness): AgentGroup {
  if (live === 'awaiting' || live === 'stuck' || live === 'silent') return 'needs'
  if (live === 'working' || live === 'queued') return 'quiet'
  return 'ended'
}

/** Waiting for you, then blocked, silent, working, queued, ended. */
export function rank(live: Liveness): number {
  const order: readonly Liveness[] = ['awaiting', 'stuck', 'silent', 'working', 'queued']
  const index = order.indexOf(live)
  return index === -1 ? order.length : index
}

/** Active (live or queued) or ended less than 30 min ago. */
export function isVisible(session: Pick<SessionInfo, 'status' | 'endedAt'>, now: number): boolean {
  if (isLive(session.status) || session.status === 'queued') return true
  const ended = session.endedAt ? Date.parse(session.endedAt) : Number.NaN
  return Number.isFinite(ended) && now - ended <= ENDED_WINDOW_MS
}
