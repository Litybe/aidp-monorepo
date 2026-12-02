import { useMutation, useQueryClient } from '@tanstack/react-query'
import { lazy, memo, Suspense, useMemo, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { f1Keys, type RemoteSession, useChatSessions, useRemoteSessions } from '../../api/f1queries'
import { apiSend } from '../../api/send'
import { BUTTON, BUTTON_PRIMARY } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { PageHeader } from '../../components/ui/PageHeader'
import { formatDateTime } from '../../lib/format'
import { Pill } from '../../components/ui/Pill'
import { RemoteStatusPill, SessionStatusPill } from './SessionStatus'

const NewSessionDialog = lazy(() => import('./NewSessionDialog'))
const NewConversationDialog = lazy(() => import('./NewConversationDialog'))

const Row = memo(function Row({ session }: { session: RemoteSession }) {
  const queryClient = useQueryClient()
  const stop = useMutation({
    retry: false,
    mutationFn: () => apiSend('DELETE', `/remote-sessions/${encodeURIComponent(session.id)}`),
    onSettled: () => queryClient.invalidateQueries({ queryKey: f1Keys.remoteSessions }),
  })
  return (
    <li className="flex flex-col gap-1 rounded-card border border-line bg-card px-3 py-2">
      <span className="flex items-center justify-between gap-2">
        <span className="min-w-0 flex-1 truncate font-medium text-ink">{session.name}</span>
        <RemoteStatusPill status={session.status} />
      </span>
      {session.startedAt ? <span className="text-xs text-ink-faint">{formatDateTime(session.startedAt)}</span> : null}
      {session.status === 'failed' && session.error ? <span className="text-xs text-rose-400">{session.error}</span> : null}
      {stop.error ? (
        <span className="text-xs text-rose-400" role="alert">
          {stop.error.message}
        </span>
      ) : null}
      <span className="flex justify-end gap-2">
        {session.url ? (
          <a href={session.url} target="_blank" rel="noreferrer" className={`${BUTTON_PRIMARY} inline-flex min-h-11 items-center`}>
            Ouvrir
          </a>
        ) : null}
        <button type="button" className={`${BUTTON} min-h-11`} disabled={stop.isPending} onClick={() => stop.mutate()}>
          {stop.isPending ? 'Arrêt…' : 'Arrêter'}
        </button>
      </span>
    </li>
  )
})

/** Groups newest-first sessions by project; projects ordered by their most recent session. */
function groupByProject(sessions: RemoteSession[]) {
  const groups = new Map<string, { id: string; name: string; sessions: RemoteSession[] }>()
  for (const session of sessions) {
    const group = groups.get(session.projectId) ?? { id: session.projectId, name: session.projectName, sessions: [] }
    group.sessions.push(session)
    groups.set(session.projectId, group)
  }
  return [...groups.values()]
}

/** Claude Code Remote Control sessions of all projects, grouped by project. */
export default function SessionsPage() {
  const sessions = useRemoteSessions()
  const [creating, setCreating] = useState(false)
  const [chatting, setChatting] = useState(false)
  const chats = (useChatSessions().data ?? []).filter((session) => session.origin?.kind === 'studio-chat')
  const groups = useMemo(() => groupByProject(sessions.data ?? []), [sessions.data])
  return (
    <div className="mx-auto max-w-3xl space-y-4">
      <PageHeader title="Sessions" subtitle="Sessions Claude Code Remote Control, par projet.">
        <button type="button" className={`${BUTTON} min-h-11`} onClick={() => setChatting(true)}>
          <Icon name="plus" size={14} />
          Nouvelle conversation
        </button>
        <button type="button" className={`${BUTTON_PRIMARY} min-h-11`} onClick={() => setCreating(true)}>
          <Icon name="plus" size={14} />
          Nouvelle session
        </button>
      </PageHeader>
      {chats.length > 0 ? (
        <section aria-label="Conversations" className="space-y-2">
          <h2 className="text-sm font-semibold text-ink">Conversations</h2>
          <ul className="space-y-2">
            {chats.map((chat) => (
              <li key={chat.id}>
                <Link to="/sessions/$id" params={{ id: chat.id }} className="flex min-h-11 items-center justify-between gap-2 rounded-card border border-line bg-card px-3 py-2">
                  <span className="min-w-0 flex-1 truncate font-medium text-ink">{chat.title || chat.prompt || chat.id}</span>
                  {chat.provider ? <Pill tone="muted">{chat.provider}</Pill> : null}
                  <SessionStatusPill status={chat.status} />
                </Link>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      {sessions.isError ? <p className="text-rose-400">Sessions illisibles : {sessions.error.message}</p> : null}
      {sessions.data?.length === 0 ? <EmptyState icon="sparkles" title="Aucune session Remote Control." hint="Démarrez-en une avec « Nouvelle session »." /> : null}
      {sessions.isPending ? <p className="text-ink-faint">Chargement…</p> : null}
      {groups.map((group) => (
        <section key={group.id} aria-label={group.name} className="space-y-2">
          <h2 className="text-sm font-semibold text-ink">{group.name}</h2>
          <ul className="space-y-2">
            {group.sessions.map((session) => (
              <Row key={session.id} session={session} />
            ))}
          </ul>
        </section>
      ))}
      {chatting ? (
        <Suspense fallback={null}>
          <NewConversationDialog onClose={() => setChatting(false)} />
        </Suspense>
      ) : null}
      {creating ? (
        <Suspense fallback={null}>
          <NewSessionDialog onClose={() => setCreating(false)} />
        </Suspense>
      ) : null}
    </div>
  )
}
