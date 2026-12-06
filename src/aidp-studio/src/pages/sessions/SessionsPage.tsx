import { lazy, memo, Suspense, useMemo, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { type RemoteSession, useChatSessions, useRemoteSessions } from '../../api/f1queries'
import { useProjects } from '../../api/queries'
import { BUTTON, BUTTON_PRIMARY, SELECT } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { PageHeader } from '../../components/ui/PageHeader'
import { formatDateTime } from '../../lib/format'
import { Pill } from '../../components/ui/Pill'
import { buildSessionList, type Bucket, type SessionItem } from './sessionList'
import { RemoteStatusPill, SessionStatusPill } from './SessionStatus'

const NewSessionDialog = lazy(() => import('./NewSessionDialog'))
const NewConversationDialog = lazy(() => import('./NewConversationDialog'))

const Row = memo(function Row({ session, projectName }: { session: RemoteSession; projectName: string }) {
  return (
    <li className="flex flex-col gap-1 rounded-card border border-line bg-card px-3 py-2">
      <span className="flex items-center justify-between gap-2">
        <span className="min-w-0 flex-1 truncate font-medium text-ink">{session.name}</span>
        <RemoteStatusPill status={session.status} />
      </span>
      <span className="text-xs text-ink-faint">{[projectName, session.startedAt ? formatDateTime(session.startedAt) : ''].filter(Boolean).join(' · ')}</span>
      {session.status === 'failed' && session.error ? <span className="text-xs text-rose-400">{session.error}</span> : null}
      {session.url ? (
        <span className="flex justify-end">
          <a href={session.url} target="_blank" rel="noreferrer" className={`${BUTTON_PRIMARY} inline-flex min-h-11 items-center`}>
            Ouvrir
          </a>
        </span>
      ) : null}
    </li>
  )
})

type Filter = 'active' | 'input' | 'done'
const FILTERS: { key: Filter; label: string; buckets: Bucket[]; empty: string }[] = [
  { key: 'active', label: 'Actives', buckets: ['input', 'active'], empty: 'Aucune session en cours.' },
  { key: 'input', label: 'À répondre', buckets: ['input'], empty: 'Rien à répondre.' },
  { key: 'done', label: 'Terminées', buckets: ['done'], empty: 'Aucune session terminée.' },
]
const DONE_CAP = 30

/** Studio conversations and Remote Control sessions in one list: to answer, in progress, finished; filter by status and project. */
export default function SessionsPage() {
  const sessions = useRemoteSessions()
  const projects = useProjects().data
  const [creating, setCreating] = useState(false)
  const [chatting, setChatting] = useState(false)
  const [filter, setFilter] = useState<Filter>('active')
  const [project, setProject] = useState('')
  const chatList = useChatSessions().data
  const items = useMemo(() => {
    const names = new Map((projects ?? []).map((p) => [p.id, p.name]))
    const chats = (chatList ?? []).filter((session) => session.origin?.kind === 'studio-chat')
    return buildSessionList(chats, sessions.data ?? [], names)
  }, [chatList, sessions.data, projects])
  const projectOptions = useMemo(() => [...new Map(items.filter((item) => item.projectId).map((item) => [item.projectId, item.projectName])).entries()], [items])
  const inProject = items.filter((item) => !project || item.projectId === project)
  const current = FILTERS.find((f) => f.key === filter) ?? FILTERS[0]!
  const count = (buckets: Bucket[]) => inProject.filter((item) => buckets.includes(item.bucket)).length
  const shown = inProject.filter((item) => current.buckets.includes(item.bucket)).slice(0, filter === 'done' ? DONE_CAP : undefined)
  const row = (item: SessionItem) =>
    item.kind === 'remote' ? (
      <Row key={item.id} session={item.remote} projectName={item.projectName} />
    ) : (
      <li key={item.id}>
        <Link to="/sessions/$id" params={{ id: item.id }} className="flex min-h-11 flex-col gap-1 rounded-card border border-line bg-card px-3 py-2">
          <span className="flex items-center justify-between gap-2">
            <span className="min-w-0 flex-1 truncate font-medium text-ink">{item.chat.title || item.chat.prompt || item.id}</span>
            {item.chat.provider ? <Pill tone="muted">{item.chat.provider}</Pill> : null}
            <SessionStatusPill status={item.chat.status} />
          </span>
          {item.projectName ? <span className="text-xs text-ink-faint">{item.projectName}</span> : null}
        </Link>
      </li>
    )
  return (
    <div className="mx-auto max-w-3xl space-y-4">
      <PageHeader title="Sessions" subtitle="Ce qui attend votre réponse, ce qui tourne, ce qui est fini.">
        <button type="button" className={`${BUTTON} min-h-11`} onClick={() => setChatting(true)}>
          <Icon name="plus" size={14} />
          Nouvelle conversation
        </button>
        <button type="button" className={`${BUTTON_PRIMARY} min-h-11`} onClick={() => setCreating(true)}>
          <Icon name="plus" size={14} />
          Nouvelle session
        </button>
      </PageHeader>
      <div className="flex flex-wrap items-center gap-2">
        {FILTERS.map((f) => {
          const n = count(f.buckets)
          const on = f.key === filter
          const warn = f.key === 'input' && n > 0 && !on
          return (
            <button
              key={f.key}
              type="button"
              aria-pressed={on}
              className={`${on ? BUTTON_PRIMARY : BUTTON} min-h-11 px-3 text-sm ${warn ? 'border-amber-900 bg-amber-950/50 text-amber-300' : ''}`}
              onClick={() => setFilter(f.key)}
            >
              {f.label} ({n})
            </button>
          )
        })}
        {projectOptions.length > 1 ? (
          <select aria-label="Projet" className={`${SELECT} min-h-11 w-full`} value={project} onChange={(event) => setProject(event.target.value)}>
            <option value="">Tous les projets</option>
            {projectOptions.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        ) : null}
      </div>
      {sessions.isError ? <p className="text-rose-400">Sessions illisibles : {sessions.error.message}</p> : null}
      {sessions.isPending ? <p className="text-ink-faint">Chargement…</p> : null}
      {!sessions.isPending && shown.length === 0 ? (
        <EmptyState icon="sparkles" title={current.empty} hint={filter === 'active' ? 'Démarrez-en une avec « Nouvelle session ».' : undefined} />
      ) : null}
      {shown.length > 0 ? <ul className="space-y-2">{shown.map(row)}</ul> : null}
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
