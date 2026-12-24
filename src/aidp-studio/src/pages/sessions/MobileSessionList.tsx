import { Button } from '../../components/ui/Button'
import { Select } from '../../components/ui/Fields'
import { Link } from '@tanstack/react-router'
import { useMemo, useState } from 'react'
import { useAllSessions, useRemoteSessions } from '../../api/f1queries'
import { useProjects } from '../../api/queries'
import { useUiPrefs } from '../../api/uiPrefs'
import { SessionKindFilter } from '../../components/SessionKindFilter'
import { BUTTON, BUTTON_PRIMARY } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'
import { formatDateTime } from '../../lib/format'
import { buildSessionList, isWorkflowSession, ofKind, sessionTitle, type Bucket, type SessionItem } from './sessionList'
import { RemoteStatusPill, SessionStatusPill } from './SessionStatus'
import { RenameSessionButton, SessionTitleInput, useRenameSession } from './SessionTitleEditor'
import { Skeleton } from '../../components/ui/Skeleton'

type Filter = 'active' | 'input' | 'done' | 'archived'
const FILTERS: { key: Filter; label: string; buckets: Bucket[]; empty: string }[] = [
  { key: 'active', label: 'Actives', buckets: ['input', 'active'], empty: 'Aucune session en cours.' },
  { key: 'input', label: 'À répondre', buckets: ['input'], empty: 'Rien à répondre.' },
  { key: 'done', label: 'Terminées', buckets: ['done'], empty: 'Aucune session terminée.' },
  { key: 'archived', label: 'Archivées', buckets: ['input', 'active', 'done'], empty: 'Aucune session archivée.' },
]
const DONE_CAP = 30
const ROW = 'flex flex-col gap-1 rounded-card border border-line bg-card px-3 py-2.5'

function Row({ item, onRename }: { item: SessionItem; onRename: (id: string, title: string) => void }) {
  const [editing, setEditing] = useState(false)
  if (item.kind === 'remote') {
    const { remote } = item
    return (
      <li className={ROW}>
        <span className="flex items-center justify-between gap-2">
          <span className="min-w-0 flex-1 truncate font-medium text-ink">{remote.name}</span>
          <RemoteStatusPill status={remote.status} />
        </span>
        <span className="text-xs text-ink-faint">{[item.projectName, remote.startedAt ? formatDateTime(remote.startedAt) : ''].filter(Boolean).join(' · ')}</span>
        {remote.status === 'failed' && remote.error ? <span className="text-xs text-err">{remote.error}</span> : null}
        {remote.url && /^https?:\/\//i.test(remote.url) ? (
          <span className="flex justify-end">
            <a href={remote.url} target="_blank" rel="noreferrer" className={`${BUTTON_PRIMARY} min-h-11 px-4 text-sm`}>
              Ouvrir
            </a>
          </span>
        ) : null}
      </li>
    )
  }
  const { chat } = item
  const title = sessionTitle(chat)
  const place = [item.projectName, chat.workspace?.branch].filter(Boolean).join(' · ')
  if (editing) {
    return (
      <li className={`${ROW} min-h-14 justify-center`}>
        <span className="flex items-center justify-between gap-2">
          <SessionTitleInput
            value={title}
            className="min-w-0 flex-1"
            onCommit={(next) => {
              setEditing(false)
              onRename(item.id, next)
            }}
            onCancel={() => setEditing(false)}
          />
          {chat.provider ? <Pill tone="muted">{chat.provider}</Pill> : null}
          <SessionStatusPill status={chat.status} />
        </span>
        {item.projectName ? <span className="text-xs text-ink-faint">{item.projectName}</span> : null}
      </li>
    )
  }
  return (
    <li>
      <Link to="/sessions/$id" params={{ id: item.id }} className={`${ROW} min-h-14 justify-center`}>
        <span className="flex items-center justify-between gap-2">
          {isWorkflowSession(chat) ? <Icon name="bolt" size={14} role="img" aria-label="Session de workflow" aria-hidden={false} className="shrink-0 text-accent" /> : null}
          <span className="min-w-0 flex-1 truncate font-medium text-ink">{title}</span>
          <RenameSessionButton title={title} onClick={() => setEditing(true)} />
          {chat.provider ? <Pill tone="muted">{chat.provider}</Pill> : null}
          <SessionStatusPill status={chat.status} />
        </span>
        {place ? <span className="text-xs break-words text-ink-faint">{place}</span> : null}
      </Link>
    </li>
  )
}

/** Sessions home: studio conversations and Remote Control sessions in one flat list (Actives, À répondre, Terminées, Archivées); a conversation opens on `/sessions/$id`. */
export function MobileSessionList() {
  const sessions = useRemoteSessions()
  const projects = useProjects().data
  const chatList = useAllSessions()
  const kind = useUiPrefs().sessionKind
  const rename = useRenameSession()
  const [filter, setFilter] = useState<Filter>('active')
  const [project, setProject] = useState('')
  const items = useMemo(() => {
    const names = new Map((projects ?? []).map((p) => [p.id, p.name]))
    return ofKind(buildSessionList(chatList, sessions.data ?? [], names), kind)
  }, [chatList, sessions.data, projects, kind])
  const projectOptions = useMemo(() => [...new Map(items.filter((item) => item.projectId).map((item) => [item.projectId, item.projectName])).entries()], [items])
  const isArchived = (item: SessionItem) => item.kind === 'chat' && item.chat.archived === true
  const inProject = items.filter((item) => (!project || item.projectId === project) && (filter === 'archived') === isArchived(item))
  const archivedCount = items.filter((item) => (!project || item.projectId === project) && isArchived(item)).length
  const current = FILTERS.find((f) => f.key === filter) ?? FILTERS[0]!
  const count = (key: Filter, buckets: Bucket[]) => (key === 'archived' ? archivedCount : items.filter((item) => (!project || item.projectId === project) && !isArchived(item) && buckets.includes(item.bucket)).length)
  const shown = inProject.filter((item) => current.buckets.includes(item.bucket)).slice(0, filter === 'done' ? DONE_CAP : undefined)
  return (
    <div className="space-y-3">
      <header className="flex items-center gap-2">
        <h1 className="min-w-0 flex-1 text-xl font-semibold tracking-tight text-ink">Sessions</h1>
        <Link to="/sessions/new" className={`${BUTTON} size-11 px-0`} aria-label="Nouvelle conversation" title="Nouvelle conversation">
          <Icon name="chat" size={20} />
        </Link>
      </header>
      <SessionKindFilter className="w-full" />
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
        {FILTERS.map((f) => {
          const n = count(f.key, f.buckets)
          const on = f.key === filter
          const warn = f.key === 'input' && n > 0 && !on
          return (
            <Button variant={on ? 'primary' : 'secondary'}
              key={f.key}
              aria-pressed={on}
              className={`min-h-11 text-sm ${warn ? 'border-accent/60 bg-accent-soft text-accent' : ''}`}
              onClick={() => setFilter(f.key)}
            >
              {f.label} ({n})
            </Button>
          )
        })}
        {projectOptions.length > 1 ? (
          <Select aria-label="Projet" className="col-span-full min-h-11 w-full text-base" value={project} onChange={(event) => setProject(event.target.value)}>
            <option value="">Tous les projets</option>
            {projectOptions.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </Select>
        ) : null}
      </div>
      {sessions.isError ? <p className="text-err">Sessions illisibles : {sessions.error.message}</p> : null}
      {sessions.isPending ? <Skeleton /> : null}
      {!sessions.isPending && shown.length === 0 ? <EmptyState icon="sparkles" title={current.empty} hint={filter === 'active' ? 'Démarrez-en une avec le bouton +.' : undefined} /> : null}
      {shown.length > 0 ? (
        <ul className="space-y-2">
          {shown.map((item) => (
            <Row key={item.id} item={item} onRename={(id, title) => rename.mutate({ id, title })} />
          ))}
        </ul>
      ) : null}
    </div>
  )
}
