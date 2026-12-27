import { WORKFLOW_ORIGINS, type RemoteSession } from '../../api/f1queries'
import type { SessionInfo } from '../../api/types'
import type { SessionKindFilter } from '../../api/uiPrefs'

export type Bucket = 'input' | 'active' | 'done'

export type SessionItem =
  | { kind: 'chat'; id: string; bucket: Bucket; projectId: string; projectName: string; at: number; chat: SessionInfo }
  | { kind: 'remote'; id: string; bucket: Bucket; projectId: string; projectName: string; at: number; remote: RemoteSession }

/** A session a run, a flow or a PR fix started on its own. */
export const isWorkflowSession = (chat: Pick<SessionInfo, 'origin'>): boolean => WORKFLOW_ORIGINS.includes(chat.origin?.kind ?? '')

/** The agent of a live workflow session works for its run: the user must take it over to write to it. */
export const isRunByWorkflow = (chat: Pick<SessionInfo, 'origin' | 'autoClose'>): boolean => isWorkflowSession(chat) && chat.autoClose !== false

/** The title shown for a session: `GH-827 · executor` for a stage the daemon named `<run id> / executor`. `local` is an older local title. */
export function sessionTitle(chat: SessionInfo, local?: string): string {
  const { ref, label } = chat.origin ?? {}
  if (chat.target && label && isWorkflowSession(chat) && (!chat.title || chat.title === `${ref} / ${label}`)) return `${chat.target} · ${label}`
  return chat.title || local || chat.prompt || chat.id
}

/** Asks before ending a session; an automatic one also stops the step that waits for it. */
export const endQuestion = (chat: Pick<SessionInfo, 'origin'>): string => (isWorkflowSession(chat) ? 'Arrêter cette session ? Son étape de workflow échouera.' : 'Terminer cette session ?')

/** An ended chat continues in place, an ended workflow session in a new chat. */
export const isResumable = (chat: Pick<SessionInfo, 'origin'>): boolean => chat.origin?.kind === 'studio-chat' || isWorkflowSession(chat)

/** The sessions of the chosen kind; a Remote Control session is a conversation. */
export function ofKind(items: readonly SessionItem[], kind: SessionKindFilter): SessionItem[] {
  return items.filter((item) => kind === 'all' || (kind === 'workflows') === (item.kind === 'chat' && isWorkflowSession(item.chat)))
}

const BUCKET_ORDER: Record<Bucket, number> = { input: 0, active: 1, done: 2 }
const ACTIVE_CHAT = new Set(['queued', 'starting', 'running', 'cancelling', 'idle'])

/** À répondre (waiting for the user), En cours (working), Terminées (everything else). */
export function chatBucket(chat: SessionInfo): Bucket {
  if (chat.status === 'waiting_user' || chat.pendingQuestion) return 'input'
  return ACTIVE_CHAT.has(chat.status) ? 'active' : 'done'
}

export const remoteBucket = (remote: RemoteSession): Bucket => (remote.status === 'starting' || remote.status === 'running' ? 'active' : 'done')

const time = (value: string | null | undefined) => {
  const ms = value ? Date.parse(value) : Number.NaN
  return Number.isNaN(ms) ? 0 : ms
}

/** Chats and remote sessions in one list: À répondre first, then En cours, then Terminées; last active first in each. */
export function buildSessionList(chats: SessionInfo[], remotes: RemoteSession[], projectNames: ReadonlyMap<string, string>): SessionItem[] {
  const items: SessionItem[] = [
    ...chats.map((chat): SessionItem => {
      const projectId = chat.projectId ?? ''
      return { kind: 'chat', id: chat.id, bucket: chatBucket(chat), projectId, projectName: projectNames.get(projectId) ?? projectId, at: time(chat.lastActivityAt ?? chat.endedAt ?? chat.startedAt), chat }
    }),
    ...remotes.map((remote): SessionItem => ({
      kind: 'remote',
      id: remote.id,
      bucket: remoteBucket(remote),
      projectId: remote.projectId,
      projectName: remote.projectName,
      at: time(remote.startedAt),
      remote,
    })),
  ]
  return items.sort((a, b) => BUCKET_ORDER[a.bucket] - BUCKET_ORDER[b.bucket] || b.at - a.at)
}
