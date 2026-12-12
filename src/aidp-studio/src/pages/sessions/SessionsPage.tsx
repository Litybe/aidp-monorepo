import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { lazy, memo, Suspense, useEffect, useMemo, useRef, useState } from 'react'
import { f1Keys, type RemoteSession, useChatSessions, useRemoteSessions } from '../../api/f1queries'
import { resumeProviderSession, terminalKeys, useDaemonTerminals, useProviderSessions, type ProviderSession } from '../../api/terminals'
import { apiSend } from '../../api/send'
import type { SessionInfo } from '../../api/types'
import { BUTTON, BUTTON_PRIMARY, INPUT } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { PageHeader } from '../../components/ui/PageHeader'
import { Pill } from '../../components/ui/Pill'
import { registerContextActions } from '../../lib/contextActions'
import { nativeAvailable, openInNewWindow } from '../../desk/native'
import { formatDateTime } from '../../lib/format'
import { useIsMobile } from '../../lib/media'
import { recordUndo } from '../../lib/undo'
import { MobileSessionList } from './MobileSessionList'
import { SessionConversation } from './SessionPage'
import { SessionTerminal } from './SessionTerminal'
import { RemoteStatusPill, SessionStatusPill } from './SessionStatus'
import { isLive } from './sessionState'
import {
  effectiveSessionStatus,
  loadMetas,
  loadWorkspace,
  saveMetas,
  saveWorkspace,
  STATUS_OPTIONS,
  type LocalStatus,
  type SessionLayout,
  type SessionMeta,
  type WorkspaceState,
} from './sessionMeta'

const PAST_LIMIT = 100

const NewSessionDialog = lazy(() => import('./NewSessionDialog'))
const NewConversationDialog = lazy(() => import('./NewConversationDialog'))

const FILTERS: { key: 'all' | LocalStatus; label: string }[] = [
  { key: 'all', label: 'Tous' },
  { key: 'en_cours', label: 'En cours' },
  { key: 'a_reprendre', label: 'À reprendre' },
  { key: 'termine', label: 'Terminé' },
  { key: 'archive', label: 'Archivé' },
]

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
        {session.url && /^https?:\/\//i.test(session.url) ? (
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

function visibleSlice(openIds: string[], activeId: string | null, layout: SessionLayout, mobile: boolean): string[] {
  if (openIds.length === 0) return []
  const count = mobile || layout === '1' ? 1 : layout === '2' ? 2 : 4
  const idx = activeId ? Math.max(0, openIds.indexOf(activeId)) : 0
  const start = Math.floor(idx / count) * count
  return openIds.slice(start, start + count)
}

/** A phone gets a plain list; the multi-pane workspace is for larger screens. */
export default function SessionsPage() {
  return useIsMobile() ? <MobileSessionList /> : <SessionsWorkspace />
}

/** Claude Code Remote Control + multi-pane interactive conversations, synced with AIDP Desk. */
function SessionsWorkspace() {
  const mobile = useIsMobile()
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const sessions = useRemoteSessions()
  const daemonTerminals = useDaemonTerminals().data ?? []
  const allChats = useChatSessions().data ?? []
  const providerSessions = useProviderSessions()
  const [creating, setCreating] = useState(false)
  const [chatting, setChatting] = useState(false)
  const [search, setSearch] = useState('')
  const [filter, setFilter] = useState<'all' | LocalStatus>('all')
  const [groupBy, setGroupBy] = useState<'project' | 'status'>('project')
  const [metas, setMetas] = useState<Record<string, SessionMeta>>(loadMetas)
  const [ws, setWs] = useState<WorkspaceState>(loadWorkspace)

  useEffect(() => {
    saveWorkspace(ws)
  }, [ws])

  const updateMeta = (id: string, patch: Partial<SessionMeta>) => {
    setMetas((prev) => {
      const next = { ...prev, [id]: { ...prev[id], ...patch } }
      saveMetas(next)
      return next
    })
  }

  /** A user change of pin / status: applied, then recorded so Ctrl+Z restores the previous values. */
  const changeMeta = (id: string, patch: Partial<SessionMeta>, label: string) => {
    const before: Partial<SessionMeta> = {}
    for (const k of Object.keys(patch) as (keyof SessionMeta)[]) Object.assign(before, { [k]: metas[id]?.[k] })
    updateMeta(id, patch)
    recordUndo({ label, undo: () => updateMeta(id, before), redo: () => updateMeta(id, patch) })
  }

  const openChat = (id: string) => {
    // On a phone a conversation or a terminal takes the whole screen: its own page, without the top and tab bars.
    if (mobile) {
      void navigate({ to: '/sessions/$id', params: { id } })
      return
    }
    setWs((prev) => ({
      ...prev,
      openIds: prev.openIds.includes(id) ? prev.openIds : [...prev.openIds, id],
      activeId: id,
    }))
  }

  const closeChat = (id: string) => {
    setWs((prev) => {
      const openIds = prev.openIds.filter((item) => item !== id)
      const activeId = prev.activeId === id ? (openIds.at(-1) ?? null) : prev.activeId
      return { ...prev, openIds, activeId }
    })
  }

  const switchChat = (fromId: string, toId: string) => {
    setWs((prev) => {
      if (!prev.openIds.includes(fromId)) return prev
      const openIds = prev.openIds.map((id) => (id === fromId ? toId : id))
      return { ...prev, openIds: openIds.includes(toId) ? openIds : [...openIds, toId], activeId: toId }
    })
  }

  const chatStatus = (chat: SessionInfo): LocalStatus => effectiveSessionStatus(chat.status, metas[chat.id])
  const chatName = (chat: SessionInfo): string => metas[chat.id]?.title || chat.title || chat.prompt || chat.id

  // Right-click menu: the reversible actions of each conversation row (same code path as the row buttons).
  // The actions are read at right-click time through a ref: the effect re-registers only when the list of ids changes.
  const latest = useRef({ allChats, metas, chatStatus, chatName, changeMeta })
  useEffect(() => {
    latest.current = { allChats, metas, chatStatus, chatName, changeMeta }
  })
  const chatIdsKey = allChats.map((chat) => chat.id).join('\n')
  useEffect(() => {
    const offs = (chatIdsKey ? chatIdsKey.split('\n') : []).map((id) =>
      registerContextActions(id, () => {
        const { allChats, metas, chatStatus, chatName, changeMeta } = latest.current
        const chat = allChats.find((candidate) => candidate.id === id)
        if (!chat) return []
        const pinned = Boolean(metas[chat.id]?.pinned)
        const archived = chatStatus(chat) === 'archive'
        return [
          ...(nativeAvailable() ? [{ label: 'Ouvrir dans une nouvelle fenêtre', run: () => void openInNewWindow(`/sessions/${chat.id}`) }] : []),
          { label: pinned ? 'Désépingler' : 'Épingler', run: () => changeMeta(chat.id, { pinned: !pinned }, `${pinned ? 'désépinglage' : 'épinglage'} de ${chatName(chat)}`) },
          {
            label: archived ? 'Désarchiver' : 'Archiver',
            run: () => changeMeta(chat.id, { status: archived ? 'a_reprendre' : 'archive' }, `${archived ? 'désarchivage' : 'archivage'} de ${chatName(chat)}`),
          },
        ]
      }),
    )
    return () => offs.forEach((off) => off())
  }, [chatIdsKey])

  const filterCounts = useMemo(() => {
    const counts: Record<'all' | LocalStatus, number> = { all: 0, en_cours: 0, a_reprendre: 0, termine: 0, archive: 0 }
    for (const chat of allChats) {
      const st = chatStatus(chat)
      counts[st] += 1
      if (st !== 'archive') counts.all += 1
    }
    return counts
  }, [allChats, metas])

  const filteredChats = useMemo(() => {
    const q = search.trim().toLowerCase()
    return [...allChats]
      .filter((chat) => {
        const st = chatStatus(chat)
        if (filter === 'all' ? st === 'archive' : st !== filter) return false
        if (!q) return true
        const title = metas[chat.id]?.title || chat.title || chat.prompt || chat.id
        return title.toLowerCase().includes(q) || (chat.provider ?? '').toLowerCase().includes(q) || (chat.workspace?.path ?? '').toLowerCase().includes(q)
      })
      .sort((a, b) => Number(Boolean(metas[b.id]?.pinned)) - Number(Boolean(metas[a.id]?.pinned)))
  }, [allChats, filter, search, metas])

  const groupedChats = useMemo(() => {
    if (groupBy === 'status') {
      const map = new Map<LocalStatus, SessionInfo[]>()
      for (const chat of filteredChats) {
        const st = chatStatus(chat)
        map.set(st, [...(map.get(st) ?? []), chat])
      }
      return STATUS_OPTIONS.filter((opt) => map.has(opt.value)).map((opt) => ({ key: opt.value, label: opt.label, items: map.get(opt.value) ?? [] }))
    }
    const map = new Map<string, SessionInfo[]>()
    for (const chat of filteredChats) {
      const key = chat.workspace?.path || chat.provider || 'Conversations'
      map.set(key, [...(map.get(key) ?? []), chat])
    }
    return [...map.entries()].map(([key, items]) => ({ key, label: key.split(/[\\/]/).filter(Boolean).pop() ?? key, items }))
  }, [filteredChats, groupBy, metas])

  const past = useMemo(() => {
    const q = search.trim().toLowerCase()
    const matches = (providerSessions.data ?? [])
      .filter((p) => !q || [p.firstPrompt, p.provider, p.cwd].some((v) => v.toLowerCase().includes(q)))
      .sort((x, y) => y.modified.localeCompare(x.modified))
    const map = new Map<string, ProviderSession[]>()
    for (const p of matches.slice(0, PAST_LIMIT)) map.set(p.cwd, [...(map.get(p.cwd) ?? []), p])
    const groups = [...map.entries()].map(([cwd, items]) => ({ cwd, label: cwd.split(/[\\/]/).filter(Boolean).pop() ?? 'Sans dossier', items }))
    return { groups, cut: matches.length > PAST_LIMIT }
  }, [providerSessions.data, search])

  const resume = useMutation({
    retry: false,
    mutationFn: async (target: ProviderSession) =>
      daemonTerminals.find((t) => t.alive && (t.providerSessionId === target.id || t.claudeSessionId === target.id)) ?? (await resumeProviderSession(target)),
    onSuccess: (term) => {
      void queryClient.invalidateQueries({ queryKey: terminalKeys.all })
      openChat(`term:${term.id}`)
    },
  })

  const liveChats = useMemo(() => allChats.filter((c) => isLive(c.status)), [allChats])
  const groups = useMemo(() => groupByProject(sessions.data ?? []), [sessions.data])
  const visibleIds = visibleSlice(ws.openIds, ws.activeId, ws.layout, mobile)
  const gridClass =
    visibleIds.length <= 1
      ? 'grid-cols-1'
      : mobile || ws.layout === '1'
        ? 'grid-cols-1'
        : ws.layout === '2'
          ? 'grid-cols-1 md:grid-cols-2'
          : 'grid-cols-1 md:grid-cols-2 md:grid-rows-2'

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <PageHeader title="Sessions" subtitle="Conversations multi-agents et sessions Claude Code Remote Control.">
        <button type="button" className={`${BUTTON} min-h-11`} onClick={() => setWs((prev) => ({ ...prev, sideOpen: !prev.sideOpen }))}>
          <Icon name={ws.sideOpen ? 'chevronLeft' : 'chevronRight'} size={14} />
          {ws.sideOpen ? 'Masquer la liste' : 'Afficher la liste'}
        </button>
        <button type="button" className={`${BUTTON} min-h-11`} onClick={() => setChatting(true)}>
          <Icon name="plus" size={14} />
          Nouvelle conversation
        </button>
        <button type="button" className={`${BUTTON_PRIMARY} min-h-11`} onClick={() => setCreating(true)}>
          <Icon name="plus" size={14} />
          Nouvelle session
        </button>
      </PageHeader>

      <div className="flex min-h-0 flex-1 flex-col gap-3 md:flex-row">
        {ws.sideOpen ? (
          <aside aria-label="Liste des sessions" className="flex min-h-0 w-full shrink-0 flex-col gap-3 overflow-y-auto md:w-80 md:border-r md:border-line md:pr-3">
            {liveChats.length > 0 ? (
              <section aria-label="Sessions actives" className="space-y-1.5">
                <h2 className="text-xs font-semibold uppercase tracking-wide text-ink-faint">Actives ({liveChats.length})</h2>
                <ul className="space-y-1">
                  {liveChats.map((chat) => (
                    <li key={chat.id}>
                      <button
                        type="button"
                        onClick={() => openChat(chat.id)}
                        className={`flex min-h-10 w-full items-center justify-between gap-2 rounded-card border px-2.5 py-1.5 text-left ${
                          ws.activeId === chat.id ? 'border-accent bg-raised' : 'border-line bg-card hover:bg-raised'
                        }`}
                      >
                        <span className="min-w-0 flex-1 truncate text-xs font-medium text-ink">{metas[chat.id]?.title || chat.title || chat.prompt || chat.id}</span>
                        <SessionStatusPill status={chat.status} />
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            ) : null}

            {daemonTerminals.length > 0 ? (
              <section aria-label="Terminaux" className="space-y-1.5">
                <h2 className="text-xs font-semibold uppercase tracking-wide text-ink-faint">Terminaux ({daemonTerminals.length})</h2>
                <ul className="space-y-1">
                  {daemonTerminals.map((term) => {
                    const tabId = `term:${term.id}`
                    return (
                      <li key={term.id}>
                        <button
                          type="button"
                          onClick={() => openChat(tabId)}
                          className={`flex min-h-10 w-full items-center justify-between gap-2 rounded-card border px-2.5 py-1.5 text-left ${
                            ws.activeId === tabId ? 'border-accent bg-raised' : 'border-line bg-card hover:bg-raised'
                          }`}
                        >
                          <span className="min-w-0 flex-1 truncate text-xs font-medium text-ink">{term.title}</span>
                          <Pill tone={term.alive ? 'ok' : 'muted'} dot>
                            {term.alive ? 'en ligne' : 'arrêté'}
                          </Pill>
                        </button>
                      </li>
                    )
                  })}
                </ul>
              </section>
            ) : null}

            {past.groups.length > 0 || providerSessions.isError ? (
              <section aria-label="Sessions passées" className="space-y-1.5">
                <h2 className="text-xs font-semibold uppercase tracking-wide text-ink-faint">Sessions passées</h2>
                {allChats.length === 0 ? (
                  <input
                    type="search"
                    aria-label="Rechercher une session passée"
                    placeholder="Rechercher…"
                    className={`${INPUT} min-h-10 w-full text-xs`}
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                  />
                ) : null}
                {providerSessions.isError ? <p className="text-rose-400">Sessions passées illisibles : {providerSessions.error.message}</p> : null}
                {resume.isError ? (
                  <p className="text-rose-400" role="alert">
                    Reprise impossible : {resume.error.message}
                  </p>
                ) : null}
                {past.cut ? <p className="text-xs text-ink-faint">{PAST_LIMIT} sessions les plus récentes affichées</p> : null}
                {past.groups.map((grp) => (
                  <div key={grp.cwd} className="space-y-1">
                    <h3 className="text-xs font-semibold text-ink-muted">
                      {grp.label} ({grp.items.length})
                    </h3>
                    <ul className="space-y-1.5">
                      {grp.items.map((item) => (
                        <li key={`${item.provider}:${item.id}`} className="rounded-card border border-line bg-card px-2.5 py-2">
                          <div className="flex items-center gap-2">
                            <span className="min-w-0 flex-1 truncate text-sm font-medium text-ink">{item.firstPrompt || item.id}</span>
                            <Pill tone="muted">{item.provider}</Pill>
                          </div>
                          <div className="mt-1.5 flex items-center justify-between gap-2 text-[0.6875rem] text-ink-faint">
                            <span>{formatDateTime(item.modified)}</span>
                            <button type="button" className={`${BUTTON} min-h-10 px-2 py-1 text-xs`} disabled={resume.isPending} onClick={() => resume.mutate(item)}>
                              Reprendre
                            </button>
                          </div>
                        </li>
                      ))}
                    </ul>
                  </div>
                ))}
              </section>
            ) : null}

            {allChats.length > 0 ? (
              <section aria-label="Conversations" className="space-y-2">
                <div className="space-y-1.5">
                  <input
                    type="search"
                    aria-label="Rechercher une conversation"
                    placeholder="Rechercher…"
                    className={`${INPUT} min-h-10 w-full text-xs`}
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                  />
                  <div className="flex flex-wrap gap-1">
                    {FILTERS.map((f) => (
                      <button
                        key={f.key}
                        type="button"
                        onClick={() => setFilter(f.key)}
                        className={`rounded-full border px-2 py-0.5 text-[0.6875rem] ${
                          filter === f.key ? 'border-accent bg-accent/15 text-accent' : 'border-line text-ink-muted hover:text-ink'
                        }`}
                      >
                        {f.label} {filterCounts[f.key]}
                      </button>
                    ))}
                  </div>
                  <div className="flex gap-1 text-xs">
                    <button type="button" className={`${BUTTON} px-2 py-1 text-xs ${groupBy === 'project' ? 'border-accent text-ink' : ''}`} onClick={() => setGroupBy('project')}>
                      Par projet
                    </button>
                    <button type="button" className={`${BUTTON} px-2 py-1 text-xs ${groupBy === 'status' ? 'border-accent text-ink' : ''}`} onClick={() => setGroupBy('status')}>
                      Par statut
                    </button>
                  </div>
                </div>
                {groupedChats.map((grp) => (
                  <div key={grp.key} className="space-y-1">
                    <h3 className="text-xs font-semibold text-ink-muted">
                      {grp.label} ({grp.items.length})
                    </h3>
                    <ul className="space-y-1.5">
                      {grp.items.map((chat) => {
                        const st = chatStatus(chat)
                        const pinned = Boolean(metas[chat.id]?.pinned)
                        return (
                          <li key={chat.id} data-ctx-id={chat.id} data-ctx-title={chatName(chat)} className={`rounded-card border px-2.5 py-2 ${ws.activeId === chat.id ? 'border-accent bg-raised' : 'border-line bg-card'}`}>
                            <div className="flex items-center gap-2">
                              <button type="button" className="min-w-0 flex-1 text-left" onClick={() => openChat(chat.id)}>
                                <span className="block truncate text-sm font-medium text-ink">
                                  {pinned ? '📌 ' : ''}
                                  {metas[chat.id]?.title || chat.title || chat.prompt || chat.id}
                                </span>
                              </button>
                              {chat.provider ? <Pill tone="muted">{chat.provider}</Pill> : null}
                              <SessionStatusPill status={chat.status} />
                            </div>
                            <div className="mt-1.5 flex items-center justify-between gap-2 text-[0.6875rem] text-ink-faint">
                              <select
                                aria-label={`Statut de ${chat.title || chat.id}`}
                                className="rounded border border-line bg-panel px-1.5 py-0.5 text-[0.6875rem] text-ink-muted"
                                value={st}
                                onChange={(event) => {
                                  const status = event.target.value as LocalStatus
                                  changeMeta(chat.id, { status }, `${status === 'archive' ? 'archivage' : 'statut'} de ${chatName(chat)}`)
                                }}
                              >
                                {STATUS_OPTIONS.map((opt) => (
                                  <option key={opt.value} value={opt.value}>
                                    {opt.label}
                                  </option>
                                ))}
                              </select>
                              <button type="button" className="hover:text-ink" onClick={() => changeMeta(chat.id, { pinned: !pinned }, `${pinned ? 'désépinglage' : 'épinglage'} de ${chatName(chat)}`)}>
                                {pinned ? 'Désépingler' : 'Épingler'}
                              </button>
                            </div>
                          </li>
                        )
                      })}
                    </ul>
                  </div>
                ))}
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
          </aside>
        ) : null}

        <section aria-label="Espace de sessions" className="flex min-h-0 min-w-0 flex-1 flex-col gap-2">
          <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 rounded-card border border-line bg-panel px-2.5 py-1.5">
            <div className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto">
              {ws.openIds.map((id) => {
                const isTerm = id.startsWith('term:')
                const termId = isTerm ? id.slice(5) : null
                const termInfo = termId ? daemonTerminals.find((t) => t.id === termId) : undefined
                const info = isTerm ? undefined : allChats.find((c) => c.id === id)
                const active = ws.activeId === id
                const label = isTerm
                  ? (termInfo?.title ?? termId ?? id)
                  : (metas[id]?.title || info?.title || info?.prompt || id)
                return (
                  <span key={id} className={`inline-flex shrink-0 items-center gap-1 rounded border px-2 py-1 text-xs ${active ? 'border-accent bg-raised text-ink' : 'border-line text-ink-muted'}`}>
                    <button type="button" className="max-w-36 truncate" onClick={() => setWs((prev) => ({ ...prev, activeId: id }))}>
                      {label}
                    </button>
                    <button type="button" aria-label={`Fermer ${id}`} className="text-ink-faint hover:text-ink" onClick={() => closeChat(id)}>
                      ×
                    </button>
                  </span>
                )
              })}
              {ws.openIds.length === 0 ? <span className="text-xs text-ink-faint">Aucune conversation ouverte</span> : null}
            </div>
            {mobile ? null : (
              <div className="flex shrink-0 items-center gap-1">
                {(['1', '2', 'grid'] as const).map((mode) => (
                  <button
                    key={mode}
                    type="button"
                    className={`rounded border px-2 py-1 text-xs ${ws.layout === mode ? 'border-accent bg-raised text-ink' : 'border-line text-ink-muted'}`}
                    onClick={() => setWs((prev) => ({ ...prev, layout: mode }))}
                  >
                    {mode === '1' ? '1' : mode === '2' ? '2 côte à côte' : '2×2'}
                  </button>
                ))}
              </div>
            )}
          </div>

          {visibleIds.length > 0 ? (
            <div className={`grid min-h-0 flex-1 gap-2 ${gridClass}`}>
              {visibleIds.map((id) => {
                if (id.startsWith('term:')) {
                  const termId = id.slice(5)
                  const term = daemonTerminals.find((t) => t.id === termId)
                  if (!term) {
                    return (
                      <div key={id} className="flex items-center justify-center rounded-card border border-line bg-card p-4 text-xs text-ink-faint">
                        Terminal introuvable ({termId})
                      </div>
                    )
                  }
                  return <SessionTerminal key={id} terminal={term} onClose={() => closeChat(id)} />
                }
                return (
                  <SessionConversation
                    key={id}
                    id={id}
                    compact
                    onClose={() => closeChat(id)}
                    onSwitchSession={(nextId) => switchChat(id, nextId)}
                  />
                )
              })}
            </div>
          ) : (
            <div className="flex flex-1 items-center justify-center">
              <EmptyState icon="sparkles" title="Aucune conversation sélectionnée" hint="Ouvrez une conversation depuis le panneau de gauche ou démarrez-en une nouvelle." />
            </div>
          )}
        </section>
      </div>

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
