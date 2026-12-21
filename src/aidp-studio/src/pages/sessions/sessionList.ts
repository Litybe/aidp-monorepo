import type { RemoteSession } from '../../api/f1queries'
import type { SessionInfo } from '../../api/types'

export type Bucket = 'input' | 'active' | 'done'

export type SessionItem =
  | { kind: 'chat'; id: string; bucket: Bucket; projectId: string; projectName: string; at: number; chat: SessionInfo }
  | { kind: 'remote'; id: string; bucket: Bucket; projectId: string; projectName: string; at: number; remote: RemoteSession }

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

/** Chats and remote sessions in one list: À répondre first, then En cours, then Terminées; newest first in each. */
export function buildSessionList(chats: SessionInfo[], remotes: RemoteSession[], projectNames: ReadonlyMap<string, string>): SessionItem[] {
  const items: SessionItem[] = [
    ...chats.map((chat): SessionItem => {
      const projectId = chat.projectId ?? ''
      return { kind: 'chat', id: chat.id, bucket: chatBucket(chat), projectId, projectName: projectNames.get(projectId) ?? projectId, at: time(chat.startedAt), chat }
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
