import { Tabs } from '../../components/ui/Tabs'
import { Button } from '../../components/ui/Button'
import { Dialog } from '../../components/ui/Dialog'
import { Link } from '@tanstack/react-router'
import { useEffect, useState, type ReactNode } from 'react'
import type { SessionActivity } from '../../api/generated/SessionActivity'
import type { SessionElement } from '../../api/generated/SessionElement'
import type { SessionGit } from '../../api/generated/SessionGit'
import { useSessionElements, type SessionChangedFile } from '../../api/f1queries'
import type { SessionInfo, StreamLine } from '../../api/types'
import { Icon } from '../../components/ui/Icon'
import { clampPanelWidth, PANEL_MAX, PANEL_MIN, setSessionPanelWidth, useUiPrefs } from '../../api/uiPrefs'
import type { StreamState } from '../issue/stream'
import { ElementPreview, openLink } from './ElementPreview'
import { SessionBrowserPane } from './SessionBrowserPane'
import { AgentCard, ElementsSection, McpSection, SubagentsSection } from './SessionOverview'
import { SubagentDetailPane } from './SubagentDetailPane'
import { SessionTerminalPane } from './SessionTerminalPane'
import { readStored, writeStored } from '../../lib/storage'
import { prRepoFromUrl } from '../diff/diffModel'
import { useSubagentControls, type BackgroundRow, type SubagentRow } from './SubagentsStatusPanel'
import { SessionCiBadge, SessionPrBadge } from './SessionStatus'

const STORAGE_KEY = 'aidp.sessionPanel'

/** Open/closed state of the side panel, kept in localStorage. */
export function useSidePanelOpen(): [boolean, () => void] {
  const [open, setOpen] = useState(() => readStored(STORAGE_KEY) !== 'closed')
  useEffect(() => {
    writeStored(STORAGE_KEY, open ? 'open' : 'closed')
  }, [open])
  return [open, () => setOpen((value) => !value)]
}

/** The header button that toggles the side panel (inline >= 1280px, drawer below). */
export function SidePanelToggle({ open, onToggle }: { open: boolean; onToggle: () => void }) {
  return (
    <Button variant="icon" className={open ? 'text-accent' : ''} aria-label="Panneau de session" aria-pressed={open} title="Panneau de session" onClick={onToggle}>
      <Icon name="panel" size={16} />
    </Button>
  )
}

function Section({ title, count, children }: { title: string; count?: number | string; children: ReactNode }) {
  return (
    <details open className="border-b border-line px-3 py-2">
      <summary className="flex min-h-6 cursor-pointer items-center gap-2 text-xs font-medium text-ink-muted">
        {title}
        {count === undefined ? null : <span className="tabular-nums text-ink-faint">{count}</span>}
      </summary>
      <div className="mt-1.5 text-xs text-ink-soft">{children}</div>
    </details>
  )
}

export type PanelTab = 'details' | 'terminal' | 'browser'

const TABS: readonly { id: PanelTab; label: string }[] = [
  { id: 'details', label: 'Vue d’ensemble' },
  { id: 'terminal', label: 'Terminal' },
  { id: 'browser', label: 'Navigateur' },
]

const NONE = <p className="text-ink-faint">Rien</p>

const sign = (value: number | undefined, mark: string) => (value ? `${mark}${value}` : null)

/** Right panel of a session: overview (agent, sub-agents, MCP servers, elements), terminal, browser. Inline >= 1280px, drawer below. */
export function SessionSidePanel({
  git,
  now,
  files,
  todos,
  sessionId,
  cwd,
  tab = 'details',
  browserTarget = null,
  onTab,
  drawer = false,
  onClose,
  session,
  stream,
  subagents = [],
  background = [],
  busy = false,
  live = false,
  openFile = null,
  selectedSubagent = null,
  selectedSubagentSeq = 0,
  selectedSubagentChildren,
  onOpenSubagent,
  onClearSubagent,
  onSendToChat,
}: {
  git: SessionGit | undefined
  activity?: SessionActivity | undefined
  now: number
  lines?: readonly StreamLine[]
  files: readonly SessionChangedFile[]
  todos?: readonly { content: string; status: string }[] | undefined
  sessionId: string
  /** Folder of the session (repo or worktree): where the Terminal tab opens its shell. */
  cwd?: string | undefined
  tab?: PanelTab
  /** A page asked for the browser tab: each new `n` loads its `url`. */
  browserTarget?: { url: string; n: number } | null
  onTab?: (tab: PanelTab) => void
  drawer?: boolean
  onClose?: () => void
  session?: SessionInfo
  stream?: Pick<StreamState, 'model' | 'skills' | 'agents'>
  subagents?: readonly SubagentRow[]
  background?: readonly BackgroundRow[]
  busy?: boolean
  live?: boolean
  /** A file asked from a chat link: each new `n` opens its preview. */
  openFile?: { path: string; n: number } | null
  /** Selected sub-agent opened in the split detail view (option 1). */
  selectedSubagent?: SubagentRow | null | undefined
  selectedSubagentSeq?: number | undefined
  selectedSubagentChildren?: ReactNode
  onOpenSubagent?: ((id: string) => void) | undefined
  onClearSubagent?: (() => void) | undefined
  /** Terminal tab: « Ajouter au chat » hands the selection to the composer. */
  onSendToChat?: ((text: string) => void) | undefined
}) {
  const pr = git?.pr
  const [previewed, setPreviewed] = useState<{ sessionId: string; element: SessionElement } | null>(null)
  const [seen, setSeen] = useState(0)
  const [seenSubagent, setSeenSubagent] = useState(0)
  if (openFile && openFile.n !== seen) {
    setSeen(openFile.n)
    setPreviewed({ sessionId, element: { kind: 'file', target: openFile.path, name: openFile.path.split(/[/\\]/).pop() ?? openFile.path, at: null } })
  }
  if (selectedSubagentSeq !== seenSubagent) {
    setSeenSubagent(selectedSubagentSeq)
    setPreviewed(null)
  }
  const preview = previewed?.sessionId === sessionId ? previewed.element : null
  const elements = useSessionElements(sessionId, live)
  const controls = useSubagentControls(sessionId, live)
  const openElement = (element: SessionElement) => (element.kind === 'web' ? openLink(element.target) : setPreviewed({ sessionId, element }))
  const prefs = useUiPrefs()
  const [dragWidth, setDragWidth] = useState<number | null>(null)
  const width = dragWidth ?? prefs.sessionPanelWidth ?? (tab === 'details' ? 320 : 544)
  const tabs = onTab ? (
    <Tabs tabs={TABS} selected={tab} onSelect={onTab} label="Onglets du panneau" look="underline" className="px-2 pt-1" />
  ) : null
  const sections = (
    <>
      {session && stream ? <AgentCard session={session} stream={stream} busy={busy} /> : null}
      <SubagentsSection subagents={subagents} background={background} sessionId={sessionId} now={now} onOpen={onOpenSubagent} {...controls} />
      {session ? <McpSection provider={session.provider || 'claude'} cwd={cwd} projectId={session.projectId} sessionId={sessionId} /> : null}
      <ElementsSection elements={elements.data ?? []} onOpen={openElement} sessionId={sessionId} />
      {todos && todos.length > 0 ? (
        <Section title="Plan" count={`${todos.filter((t) => t.status === 'completed').length}/${todos.length}`}>
          <div role="progressbar" aria-label="Avancement du plan" aria-valuemin={0} aria-valuemax={todos.length} aria-valuenow={todos.filter((t) => t.status === 'completed').length} className="mb-1.5 h-1 overflow-hidden rounded-xs bg-line">
            <div className="h-full bg-accent" style={{ width: `${(todos.filter((t) => t.status === 'completed').length / todos.length) * 100}%` }} />
          </div>
          <ul className="max-h-48 space-y-1 overflow-auto" aria-label="Plan de l'agent">
            {todos.map((todo, index) => (
              <li key={index} className={todo.status === 'completed' ? 'text-ink-faint line-through' : ''}>
                {todo.status === 'completed' ? '☑' : todo.status === 'in_progress' ? '▶' : '☐'} {todo.content}
              </li>
            ))}
          </ul>
        </Section>
      ) : null}
      <Section title="Git">
        {git?.branch ? (
          <div className="space-y-1.5">
            <p className="font-mono break-all text-ink">{git.branch}</p>
            {git.isWorktree ? <p className="break-all text-ink-faint">Worktree : {git.worktreeRoot}</p> : null}
            <div className="flex flex-wrap items-center gap-2">
              {git.ci ? <SessionCiBadge ci={git.ci} /> : null}
              {pr ? <SessionPrBadge pr={pr} /> : null}
            </div>
            {git.ci && git.ci.failed.length > 0 ? <p className="text-err">Échec : {git.ci.failed.join(', ')}</p> : null}
            {pr?.blocked ? <p className="text-err">Bloquée : {pr.blockedReason ?? pr.mergeStateStatus}</p> : pr?.state === 'open' ? <p className="text-ink-faint">Mergeable : {pr.mergeable}</p> : null}
          </div>
        ) : (
          NONE
        )}
      </Section>
      <Section title="Fichiers modifiés" count={files.length}>
        {files.length > 0 ? (
          <div className="space-y-1.5">
            <ul className="space-y-0.5 font-mono">
              {files.map((file) => (
                <li key={file.path} title={file.path}>
                  <Link
                    to="/diff"
                    search={{
                      sessionId,
                      file: file.path,
                      ...(pr?.number && prRepoFromUrl(pr.url) ? { repo: prRepoFromUrl(pr.url) ?? undefined, number: pr.number } : {}),
                    }}
                    className="flex items-baseline gap-2 rounded-xs px-1 py-0.5 hover:bg-raised"
                  >
                    <span className="min-w-0 flex-1 truncate text-ink">{file.path}</span>
                    {sign(file.insertions, '+') ? <span className="text-ok tabular-nums">{sign(file.insertions, '+')}</span> : null}
                    {sign(file.deletions, '−') ? <span className="text-err tabular-nums">{sign(file.deletions, '−')}</span> : null}
                  </Link>
                </li>
              ))}
            </ul>
            <Link
              to="/diff"
              search={{
                sessionId,
                ...(pr?.number && prRepoFromUrl(pr.url) ? { repo: prRepoFromUrl(pr.url) ?? undefined, number: pr.number } : {}),
              }}
              className="inline-flex items-center gap-1 text-xs text-accent hover:underline"
            >
              <Icon name="pr" size={12} />
              Voir le diff complet
            </Link>
          </div>
        ) : (
          NONE
        )}
      </Section>
    </>
  )
  const body = tab === 'terminal' ? <div className="h-full min-h-48 p-1"><SessionTerminalPane sessionId={sessionId} cwd={cwd} onSendToChat={onSendToChat} /></div> : tab === 'browser' ? <SessionBrowserPane target={browserTarget} /> : preview ? <ElementPreview sessionId={sessionId} element={preview} onClose={() => setPreviewed(null)} /> : selectedSubagent ? <SubagentDetailPane key={selectedSubagent.id} sessionId={sessionId} row={selectedSubagent} now={now} onBack={() => onClearSubagent?.()} {...controls}>{selectedSubagentChildren}</SubagentDetailPane> : sections
  if (drawer) {
    return (
      <Dialog
        label="Panneau de session"
        onClose={() => onClose?.()}
        placement="right"
        className="flex h-full w-[340px] max-w-[92vw] flex-col border-l border-line-strong bg-panel shadow-[var(--shadow-popover)]"
      >
        <div className="flex h-12 shrink-0 items-center gap-2 border-b border-line pr-2 pl-3.5">
          <span className="text-[18px] font-semibold text-ink">Panneau</span>
          <Button variant="icon" className="ml-auto" aria-label="Fermer le panneau" onClick={onClose}>
            <Icon name="x" size={16} />
          </Button>
        </div>
        {tabs}
        <div className="min-h-0 flex-1 overflow-y-auto">{body}</div>
      </Dialog>
    )
  }
  return (
    <aside aria-label="Panneau de session" style={{ width }} className="relative flex shrink-0 flex-col border-l border-line">
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="Redimensionner le panneau de session"
        aria-valuemin={PANEL_MIN}
        aria-valuemax={PANEL_MAX}
        aria-valuenow={width}
        tabIndex={0}
        onKeyDown={(event) => {
          if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') setSessionPanelWidth(width + (event.key === 'ArrowLeft' ? 16 : -16))
        }}
        onPointerDown={(event) => {
          event.preventDefault()
          const target = event.currentTarget
          target.setPointerCapture?.(event.pointerId)
          const startX = event.clientX
          const startWidth = width
          let last = startWidth
          const move = (e: PointerEvent) => {
            last = clampPanelWidth(startWidth - (e.clientX - startX)) ?? startWidth
            setDragWidth(last)
          }
          const up = (e: PointerEvent) => {
            window.removeEventListener('pointermove', move)
            window.removeEventListener('pointerup', up)
            window.removeEventListener('pointercancel', up)
            if (target.hasPointerCapture?.(e.pointerId)) target.releasePointerCapture(e.pointerId)
            setSessionPanelWidth(last)
            setDragWidth(null)
          }
          window.addEventListener('pointermove', move)
          window.addEventListener('pointerup', up)
          window.addEventListener('pointercancel', up)
        }}
        className="absolute top-0 left-0 z-30 h-full w-2 -translate-x-1/2 cursor-col-resize hover:bg-accent/40 focus-visible:bg-accent/40"
      />
      {tabs}
      <div className="min-h-0 flex-1 overflow-y-auto">{body}</div>
    </aside>
  )
}
