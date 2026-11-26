import { Link } from '@tanstack/react-router'
import { lazy, memo, Suspense, useState } from 'react'
import { useSessions } from '../../api/f1queries'
import { useProjects } from '../../api/queries'
import type { SessionInfo } from '../../api/types'
import { useCurrentProject } from '../../components/ProjectSelector'
import { BUTTON_PRIMARY } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { PageHeader } from '../../components/ui/PageHeader'
import { formatDateTime } from '../../lib/format'
import { SessionStatusPill } from './SessionStatus'

const NewSessionDialog = lazy(() => import('./NewSessionDialog'))

const Row = memo(function Row({ session }: { session: SessionInfo }) {
  return (
    <li>
      <Link
        to="/sessions/$id"
        params={{ id: session.id }}
        className="flex min-h-14 flex-col justify-center gap-0.5 rounded-card border border-line bg-card px-3 py-2 hover:border-line-strong"
      >
        <span className="flex items-center justify-between gap-2">
          <span className="min-w-0 flex-1 truncate font-medium text-ink">{session.title || session.lastText || session.id}</span>
          <SessionStatusPill status={session.status} />
        </span>
        <span className="text-xs text-ink-faint">{formatDateTime(session.startedAt)}</span>
      </Link>
    </li>
  )
})

/** Free Claude sessions of the current project, newest first; each opens its conversation. */
export default function SessionsPage() {
  const projectId = useCurrentProject()
  const projects = useProjects()
  const sessions = useSessions(projectId)
  const [creating, setCreating] = useState(false)
  const project = projects.data?.find((entry) => entry.id === projectId)
  return (
    <div className="mx-auto max-w-3xl space-y-4">
      <PageHeader title="Sessions" subtitle={project ? `Conversations avec Claude sur ${project.name}.` : 'Conversations avec Claude.'}>
        <button type="button" className={`${BUTTON_PRIMARY} min-h-11`} disabled={!project} onClick={() => setCreating(true)}>
          <Icon name="plus" size={14} />
          Nouvelle session
        </button>
      </PageHeader>
      {sessions.isError ? <p className="text-rose-400">Sessions illisibles : {sessions.error.message}</p> : null}
      {sessions.data?.length === 0 ? <EmptyState icon="sparkles" title="Aucune session sur ce projet." hint="Démarrez-en une pour discuter avec Claude." /> : null}
      {sessions.data ? (
        <ul className="space-y-2" aria-label="Sessions">
          {sessions.data.map((session) => (
            <Row key={session.id} session={session} />
          ))}
        </ul>
      ) : sessions.isPending && projectId !== null ? (
        <p className="text-ink-faint">Chargement…</p>
      ) : null}
      {creating && project ? (
        <Suspense fallback={null}>
          <NewSessionDialog projectId={project.id} projectName={project.name} onClose={() => setCreating(false)} />
        </Suspense>
      ) : null}
    </div>
  )
}
