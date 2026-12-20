import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useMemo } from 'react'
import { apiPost, routes, useApiAction } from '../../api/actions'
import { useTickets } from '../../api/f1queries'
import { apiGet } from '../../api/client'
import { queryKeys } from '../../api/queries'
import type { SessionInfo } from '../../api/types'
import { BUTTON } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { PageHeader } from '../../components/ui/PageHeader'
import { asList } from '../../lib/format'
import { useTicker } from '../../realtime/context'
import { Duration } from '../issue/Duration'
import { LivenessChip, useLiveness, useSessionActivity } from '../issue/activity'
import { agoLabel, type Liveness } from '../issue/liveness'
import { isCancellable, isLive } from '../sessions/sessionState'
import { AGENT_GROUPS, groupOf, isVisible, rank } from './agents'
import { McpServersSection } from './McpServersSection'

/** Group of a session before its stream is read: the stream only refines the label of each row. */
function coarseLiveness(session: SessionInfo): Liveness {
  if (session.pendingQuestion || session.status === 'waiting_user') return 'awaiting'
  if (session.status === 'queued' || session.status === 'starting') return 'queued'
  if (session.status === 'idle') return 'idle'
  if (isLive(session.status)) return 'working'
  return session.status === 'done' ? 'done' : 'failed'
}

function AgentRow({ session, title }: { session: SessionInfo; title: string }) {
  const queryClient = useQueryClient()
  const cancel = useApiAction(() => apiPost(routes.sessionCancel(session.id)).then(() => queryClient.invalidateQueries({ queryKey: queryKeys.sessions })))
  const activity = useSessionActivity(session.id)
  const liveness = useLiveness(activity)
  const ago = useTicker((now) => agoLabel(activity.stream.lastEventAt, now))
  const lastLine = session.lastText?.split(/\s+/).join(' ').slice(0, 220)
  const question = session.pendingQuestion?.questions[0]?.question
  return (
    <li className="flex flex-col gap-1 rounded-card border border-line bg-card px-3 py-2">
      <span className="flex flex-wrap items-center gap-2">
        {session.target ? (
          <Link to="/issue/$key" params={{ key: session.target }} className="font-mono font-semibold text-accent hover:underline">
            {session.target}
          </Link>
        ) : null}
        <Link to="/sessions/$id" params={{ id: session.id }} className="min-w-0 flex-1 truncate font-medium text-ink hover:underline" title={title}>
          {title}
        </Link>
        <LivenessChip liveness={liveness} />
      </span>
      <span className="flex flex-wrap items-center gap-x-3 text-xs text-ink-faint">
        <span>{session.templateId ?? '-'}</span>
        <span>{session.model ?? 'modèle par défaut'}</span>
        <span>
          durée <Duration start={session.startedAt} end={session.endedAt} />
        </span>
        {isLive(session.status) ? <span>activité : {ago}</span> : null}
        {session.context ? <span>contexte {Math.round(session.context.percent)} %</span> : null}
      </span>
      {question ? <span className="text-sm text-accent">? {question.slice(0, 240)}</span> : null}
      {lastLine ? <span className="truncate font-mono text-xs text-ink-muted">{lastLine}</span> : null}
      <span className="flex justify-end gap-2">
        {session.target ? (
          <Link to="/issue/$key" params={{ key: session.target }} className={BUTTON}>
            Ouvrir le ticket
          </Link>
        ) : null}
        <Link to="/sessions/$id" params={{ id: session.id }} className={BUTTON}>
          Ouvrir la session
        </Link>
        {isCancellable(session.status) ? (
          <button type="button" className={BUTTON} disabled={cancel.feedback.pending} onClick={() => cancel.run()}>
            Arrêter
          </button>
        ) : null}
      </span>
    </li>
  )
}

export default function AgentsPage() {
  const sessions = useQuery({
    queryKey: [...queryKeys.sessions, 'all'] as const,
    queryFn: async ({ signal }) => asList<SessionInfo>(await apiGet<unknown>('/sessions?limit=200', signal)),
    retry: false,
  })
  const tickets = useTickets()
  const titles = useMemo(() => new Map((tickets.data ?? []).map((ticket) => [ticket.key, ticket.summary])), [tickets.data])
  const now = useTicker((tick) => tick - (tick % 30_000))
  const rows = useMemo(() => {
    return (sessions.data ?? [])
      .filter((session) => isVisible(session, now))
      .map((session) => ({ session, live: coarseLiveness(session) }))
      .sort((a, b) => rank(a.live) - rank(b.live) || Date.parse(b.session.startedAt ?? '') - Date.parse(a.session.startedAt ?? ''))
  }, [sessions.data, now])
  if (sessions.isPending) return <p className="text-ink-faint">Chargement…</p>
  if (sessions.isError) {
    return (
      <div className="w-full space-y-6">
        <p className="text-err">Agents illisibles : {sessions.error.message}</p>
        <McpServersSection />
      </div>
    )
  }
  return (
    <div className="w-full space-y-6">
      <PageHeader title="Agents" subtitle="Sessions actives et terminées depuis 30 min ; celles qui attendent quelque chose en premier." />
      {rows.length === 0 ? <EmptyState icon="bot" title="Aucune session active ni terminée depuis 30 min." /> : null}
      {AGENT_GROUPS.map((group) => {
        const list = rows.filter((row) => groupOf(row.live) === group.id)
        if (list.length === 0) return null
        return (
          <section key={group.id} aria-label={group.title} className="space-y-2">
            <h2 className="flex items-center gap-2 border-b border-line pb-1.5 text-[13px] font-semibold text-ink">
              {group.title}
              <span className="font-sans text-xs font-medium text-ink-faint tabular-nums">{list.length}</span>
            </h2>
            <ul className="space-y-2">
              {list.map(({ session }) => (
                <AgentRow key={session.id} session={session} title={(session.target ? titles.get(session.target) : undefined) ?? session.title ?? 'session'} />
              ))}
            </ul>
          </section>
        )
      })}
      <McpServersSection />
    </div>
  )
}
