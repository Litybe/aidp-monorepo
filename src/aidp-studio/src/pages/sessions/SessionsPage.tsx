import { lazy, Suspense, useState } from 'react'
import { useChatSessions } from '../../api/f1queries'
import { useDaemonTerminals } from '../../api/terminals'
import { BUTTON, BUTTON_PRIMARY } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { PageHeader } from '../../components/ui/PageHeader'
import { useIsMobile } from '../../lib/media'
import { MobileSessionList } from './MobileSessionList'
import { SessionConversation } from './SessionPage'
import { SessionTerminal } from './SessionTerminal'
import { loadMetas, saveWorkspace, useWorkspace, type SessionLayout } from './sessionMeta'

const NewSessionDialog = lazy(() => import('./NewSessionDialog'))
const NewConversationDialog = lazy(() => import('./NewConversationDialog'))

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

/** Multi-pane interactive conversations & terminals; the unified Sidebar holds the session list. */
function SessionsWorkspace() {
  const mobile = useIsMobile()
  const daemonTerminals = useDaemonTerminals().data ?? []
  const allChats = useChatSessions().data ?? []
  const [creating, setCreating] = useState(false)
  const [chatting, setChatting] = useState(false)
  const [metas] = useState(loadMetas)
  const ws = useWorkspace()

  const closeChat = (id: string) => {
    const openIds = ws.openIds.filter((item) => item !== id)
    const activeId = ws.activeId === id ? (openIds.at(-1) ?? null) : ws.activeId
    saveWorkspace({ ...ws, openIds, activeId })
  }

  const switchChat = (fromId: string, toId: string) => {
    if (!ws.openIds.includes(fromId)) return
    const openIds = ws.openIds.map((id) => (id === fromId ? toId : id))
    saveWorkspace({ ...ws, openIds: openIds.includes(toId) ? openIds : [...openIds, toId], activeId: toId })
  }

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
        <button type="button" className={BUTTON} onClick={() => setChatting(true)}>
          <Icon name="plus" size={14} />
          Nouvelle conversation
        </button>
        <button type="button" className={BUTTON_PRIMARY} onClick={() => setCreating(true)}>
          <Icon name="plus" size={14} />
          Nouvelle session
        </button>
      </PageHeader>

      <section aria-label="Espace de sessions" className="flex min-h-0 min-w-0 flex-1 flex-col">
        <div className="flex h-[34px] shrink-0 items-end justify-between gap-2 border-b border-line px-1">
          <div className="flex min-w-0 flex-1 items-end gap-0.5 overflow-x-auto">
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
                <span
                  key={id}
                  className={`inline-flex h-[34px] shrink-0 items-center gap-1.5 rounded-t-sm border px-2.5 text-xs ${
                    active ? 'relative top-px border-line border-b-card bg-card font-semibold text-ink' : 'border-transparent text-ink-muted hover:text-ink'
                  }`}
                >
                  <button type="button" className="max-w-40 truncate" onClick={() => saveWorkspace({ ...ws, activeId: id })}>
                    {label}
                  </button>
                  <button type="button" aria-label={`Fermer ${id}`} className="text-ink-faint hover:text-ink" onClick={() => closeChat(id)}>
                    ×
                  </button>
                </span>
              )
            })}
            {ws.openIds.length === 0 ? <span className="self-center px-2 text-xs text-ink-faint">Aucune conversation ouverte</span> : null}
          </div>
          {mobile ? null : (
            <div className="mb-1 flex shrink-0 items-center gap-1">
              {(['1', '2', 'grid'] as const).map((mode) => (
                <button
                  key={mode}
                  type="button"
                  className={`h-6 rounded-sm border px-2 text-xs ${ws.layout === mode ? 'border-accent bg-raised text-ink' : 'border-line text-ink-muted hover:text-ink'}`}
                  onClick={() => saveWorkspace({ ...ws, layout: mode })}
                >
                  {mode === '1' ? '1' : mode === '2' ? '2 côte à côte' : '2×2'}
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="flex min-h-0 flex-1 flex-col pt-2">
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
              <EmptyState icon="sparkles" title="Aucune conversation sélectionnée" hint="Ouvrez une session depuis la barre latérale ou démarrez-en une nouvelle." />
            </div>
          )}
        </div>
      </section>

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
