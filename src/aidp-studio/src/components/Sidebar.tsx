import { useMutation, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate, useRouterState } from '@tanstack/react-router'
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from 'react'
import { IS_DESK } from '../api/base'
import { requestOpenTab } from '../desk/tabs'
import { useChatSessions, useRemoteSessions } from '../api/f1queries'
import { apiSend } from '../api/send'
import { queryKeys, useProjects } from '../api/queries'
import { resumeProviderSession, terminalKeys, useDaemonTerminals, useProviderSessions, type ProviderSession } from '../api/terminals'
import { applyColorToSessions, clampSidebarWidth, hydrateSessionAppearance, moveProject, orderProjects, setProjectAppearance, setProjectOrder, setSectionFolded, setSessionAppearance, setSessionGroupMode, setSidebarWidth, shiftProject, SIDEBAR_MAX, SIDEBAR_MIN, useUiPrefs, type SessionAppearance } from '../api/uiPrefs'
import { prefetchProps } from '../pages/prefetchProps'
import { sessionStateView } from '../pages/sessions/SessionStatus'
import { buildSessionList, type SessionItem } from '../pages/sessions/sessionList'
import { loadMetas, openSessionInWorkspace, useWorkspace } from '../pages/sessions/sessionMeta'
import { SessionTitleInput, useRenameSession } from '../pages/sessions/SessionTitleEditor'
import { useIsTablet } from '../lib/media'
import { modelLabel, providerName } from '../lib/providerLabel'
import { useTicker } from '../realtime/context'
import { groupByDate, groupByStatus, type SessionSectionData } from './sessionGroups'
import { DaemonIndicator } from './DaemonIndicator'
import { InboxBadge } from './InboxBadge'
import { MemoryBadge } from './MemoryBadge'
import { SIDEBAR_MORE_ITEMS, SIDEBAR_PRIMARY_ITEMS, type NavItem } from './nav'
import { ProjectSelector } from './ProjectSelector'
import { Icon, type IconName } from './ui/Icon'

const NewConversationDialog = lazy(() => import('../pages/sessions/NewConversationDialog'))

const STORAGE_KEY = 'aidp-studio.sidebar'
const PAST_LIMIT = 100
const EMPTY: never[] = []

/** Session colours, a calm palette that reads on both themes. */
export const SESSION_COLORS: Record<string, string> = {
  rose: '#e5738a',
  orange: '#e8985a',
  amber: '#d9b44a',
  green: '#6fbf73',
  teal: '#4fb3a9',
  blue: '#5b9bd5',
  violet: '#9a7fd6',
  slate: '#8b95a5',
}
export const SESSION_ICONS: readonly IconName[] = ['chat', 'code', 'bolt', 'sparkles', 'doc', 'alert', 'map', 'art', 'terminal', 'branch', 'bot', 'shield']

/** Places a popover (`position: fixed`) under its parent, right-aligned, shifted into the viewport; right of it when that would leave the screen (collapsed rail). The session list scrolls and clips an absolute popover. */
function useAnchoredPlacement(): { ref: (el: HTMLDivElement | null) => void; rootRef: RefObject<HTMLDivElement | null>; style: CSSProperties } {
  const rootRef = useRef<HTMLDivElement | null>(null)
  const [style, setStyle] = useState<CSSProperties>({ position: 'fixed', visibility: 'hidden' })
  const ref = useCallback(
    (el: HTMLDivElement | null) => {
      rootRef.current = el
      const anchor = el?.parentElement
      if (!el || !anchor) return
      const a = anchor.getBoundingClientRect()
      const left = a.right - el.offsetWidth >= 8 ? a.right - el.offsetWidth : a.right + 4
      const below = a.bottom + 4
      const top = below + el.offsetHeight <= window.innerHeight - 8 ? below : Math.max(8, window.innerHeight - el.offsetHeight - 8)
      setStyle({ position: 'fixed', top, left })
    },
    [],
  )
  return { ref, rootRef, style }
}

/** Small popover: pick the colour and the icon of a session or of a project. */
function AppearancePopover({ id, scope = 'session', sessionIds, onClose }: { id: string; scope?: 'session' | 'project'; sessionIds?: readonly string[]; onClose: () => void }) {
  const prefs = useUiPrefs()
  const isProject = scope === 'project'
  const appearance = (isProject ? prefs.projectAppearance : prefs.sessionAppearance)[id] ?? {}
  const apply = (next: SessionAppearance) => {
    if (!isProject) return setSessionAppearance(id, next)
    setProjectAppearance(id, next)
    // A project colour is uniform: it reaches the project's visible sessions.
    if (next.color !== appearance.color && sessionIds?.length) applyColorToSessions(sessionIds, next.color)
  }
  const { ref: placeRef, rootRef: root, style: placement } = useAnchoredPlacement()
  useEffect(() => {
    const onDown = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) onClose()
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose()
    }
    document.addEventListener('mousedown', onDown)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('mousedown', onDown)
      document.removeEventListener('keydown', onKey)
    }
  }, [onClose, root])
  return (
    <div ref={placeRef} role="dialog" aria-label={isProject ? 'Apparence du projet' : 'Apparence de la session'} style={placement} className="z-40 w-48 rounded-card border border-line-strong bg-card p-2 font-sans text-ink not-italic shadow-[var(--shadow-popover)]">
      <div className="px-0.5 pb-1 text-[10px] uppercase text-ink-faint">Couleur</div>
      <div className="flex flex-wrap gap-1.5">
        {Object.entries(SESSION_COLORS).map(([name, hex]) => (
          <button
            key={name}
            type="button"
            aria-label={`Couleur ${name}`}
            aria-pressed={appearance.color === name}
            onClick={() => apply({ ...appearance, color: appearance.color === name ? undefined : name })}
            className={`size-5 rounded-full border-2 ${appearance.color === name ? 'border-ink' : 'border-transparent'}`}
            style={{ backgroundColor: hex }}
          />
        ))}
      </div>
      <div className="px-0.5 pt-2 pb-1 text-[10px] uppercase text-ink-faint">Icône</div>
      <div className="flex flex-wrap gap-1">
        {SESSION_ICONS.map((name) => (
          <button
            key={name}
            type="button"
            aria-label={`Icône ${name}`}
            aria-pressed={appearance.icon === name}
            onClick={() => apply({ ...appearance, icon: appearance.icon === name ? undefined : name })}
            className={`grid size-7 place-items-center rounded-sm text-ink-muted hover:bg-raised hover:text-ink ${appearance.icon === name ? 'bg-raised text-ink' : ''}`}
          >
            <Icon name={name} size={14} />
          </button>
        ))}
      </div>
      <button type="button" onClick={() => apply({})} className="mt-2 w-full rounded-sm px-1 py-1 text-left text-xs text-ink-faint hover:bg-raised hover:text-ink">
        Réinitialiser
      </button>
    </div>
  )
}

/** Right-click / `…` menu of a session: rename, appearance, archive, delete. */
function SessionMenu({ onClose, onRename, onAppearance, onArchive, onDelete }: { onClose: () => void; onRename?: (() => void) | undefined; onAppearance: () => void; onArchive: () => void; onDelete: () => void }) {
  const { ref: placeRef, rootRef: root, style: placement } = useAnchoredPlacement()
  useEffect(() => {
    const onDown = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) onClose()
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose()
    }
    document.addEventListener('mousedown', onDown)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('mousedown', onDown)
      document.removeEventListener('keydown', onKey)
    }
  }, [onClose, root])
  const item = 'block w-full rounded-sm px-2 py-1 text-left text-xs hover:bg-raised'
  const run = (action: () => void) => () => {
    onClose()
    action()
  }
  return (
    <div ref={placeRef} role="menu" aria-label="Actions de la session" style={placement} className="z-40 w-40 rounded-card border border-line-strong bg-card p-1 shadow-[var(--shadow-popover)]">
      {onRename ? (
        <button type="button" role="menuitem" className={`${item} text-ink`} onClick={run(onRename)}>
          Renommer
        </button>
      ) : null}
      <button type="button" role="menuitem" className={`${item} text-ink`} onClick={run(onAppearance)}>
        Apparence
      </button>
      <button type="button" role="menuitem" className={`${item} text-ink`} onClick={run(onArchive)}>
        Archiver
      </button>
      <button type="button" role="menuitem" className={`${item} text-err`} onClick={run(onDelete)}>
        Supprimer
      </button>
    </div>
  )
}

const STATUS_LABEL: Record<string, string> = { queued: 'En attente', starting: 'Démarrage', running: 'En cours', waiting_user: 'À répondre', cancelling: 'Arrêt en cours', idle: 'Inactif', done: 'Terminée', completed: 'Terminée', failed: 'Échec', orphaned: 'Interrompue', exited: 'Terminée' }

/** Compact « bot + count » marker of a session with running sub-agents. `corner` pins it on a rail icon. */
function SubagentBadge({ count, corner }: { count: number; corner?: boolean }) {
  if (count <= 0) return null
  return (
    <span data-testid="subagent-badge" title={`${count} sous-agent${count > 1 ? 's' : ''} actif${count > 1 ? 's' : ''}`} aria-label={`${count} sous-agents actifs`} className={`inline-flex shrink-0 items-center gap-0.5 rounded-full bg-accent/15 px-1 font-mono text-[10px] leading-4 text-accent ${corner ? 'pointer-events-none absolute -right-0.5 -top-0.5' : ''}`}>
      <Icon name="bot" size={10} className="animate-pulse" />
      {count}
    </span>
  )
}

/** Compact fixed card shown next to a hovered or focused session row; never takes the pointer. */
function SessionHoverCard({ item, title, rect }: { item: SessionItem; title: string; rect: DOMRect }) {
  const WIDTH = 256
  const chat = item.kind === 'chat' ? item.chat : null
  const status = chat ? chat.status : item.kind === 'remote' ? item.remote.status : ''
  const left = rect.right + 8 + WIDTH <= window.innerWidth - 8 ? rect.right + 8 : Math.max(8, Math.min(rect.left - WIDTH - 8, window.innerWidth - WIDTH - 8))
  const top = Math.max(8, Math.min(rect.top, window.innerHeight - 200))
  const branch = chat?.workspace?.branch
  const model = [chat?.provider ? providerName(chat.provider) : item.kind === 'remote' ? 'remote' : '', chat?.model].filter(Boolean).join(' · ')
  const activeTasks = (chat?.tasks ?? []).filter((task) => task.status === 'in_progress')
  const activeSubagents = chat?.activeSubagents ?? 0
  const row = (label: string, value: ReactNode) => (value ? <div className="flex gap-2"><dt className="w-14 shrink-0 text-ink-faint">{label}</dt><dd className="min-w-0 flex-1 break-words text-ink-soft">{value}</dd></div> : null)
  return (
    <div role="tooltip" data-testid="session-hover" style={{ position: 'fixed', top, left, width: WIDTH, maxHeight: window.innerHeight - 16 }} className="pointer-events-none z-50 overflow-hidden rounded-card border border-line-strong bg-card p-2.5 text-xs shadow-[var(--shadow-popover)]">
      <p className="mb-1.5 line-clamp-3 text-[13px] font-medium break-words text-ink">{title}</p>
      <dl className="space-y-0.5">
        {row('Statut', STATUS_LABEL[status] ?? status)}
        {row('Projet', item.projectName)}
        {row('Branche', branch)}
        {row('Modèle', model)}
        {row('Âge', item.at ? <ShortAge ms={item.at} /> : null)}
        {row('Sous-agents', activeSubagents > 0 ? `${activeSubagents} actif${activeSubagents > 1 ? 's' : ''}` : null)}
      </dl>
      {activeTasks.length > 0 ? (
        <div data-slot="subagents" className="mt-1.5 border-t border-line pt-1.5 text-ink-soft">
          <p className="text-ink-faint">Actifs ({activeTasks.length})</p>
          <ul className="list-disc pl-4">{activeTasks.slice(0, 3).map((task) => <li key={task.id} className="truncate">{task.subject}</li>)}</ul>
        </div>
      ) : null}
    </div>
  )
}

function readCollapsed(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === 'collapsed'
  } catch {
    return false
  }
}

function writeCollapsed(collapsed: boolean): void {
  try {
    localStorage.setItem(STORAGE_KEY, collapsed ? 'collapsed' : 'open')
  } catch {
    // Storage disabled: the choice lasts for this page only.
  }
}

function shortAge(ms: number, nowMs: number): string {
  if (!ms) return ''
  const diff = Math.max(0, nowMs - ms)
  const mins = Math.floor(diff / 60_000)
  if (mins < 60) return `${Math.max(1, mins)} min`
  const hours = Math.floor(mins / 60)
  if (hours < 24) return `${hours} h`
  return `${Math.floor(hours / 24)} j`
}

/** Relative age that re-renders by itself on the 1 Hz ticker, so the sidebar around it does not. */
function ShortAge({ ms }: { ms: number }) {
  const label = useTicker((now) => shortAge(ms, now))
  return <>{label}</>
}

/** Row tag: « N sous-agents » when some run, else « À répondre » while the user is awaited, « Inactif » when the agent waits for a message, « En cours » while it works. */
function StatusTag({ subagents, status }: { subagents: number; status: string }) {
  const working = status === 'starting' || status === 'running' || status === 'waiting_user' || status === 'cancelling'
  if (subagents <= 0 && status === 'idle') {
    return (
      <span data-testid="idle-tag" className="inline-flex shrink-0 items-center gap-1 rounded-full bg-raised px-1.5 text-[10px] leading-4 text-ink-muted">
        <span aria-hidden="true" className="size-2 shrink-0 rounded-full bg-ink-faint" />
        Inactif
      </span>
    )
  }
  if (subagents <= 0 && !working) return null
  const tagTone: Record<string, string> = {
    waiting_user: 'bg-ss-waiting/15 text-ss-waiting',
    starting: 'bg-ss-starting/15 text-ss-starting',
    running: 'bg-ss-running/15 text-ss-running',
    cancelling: 'bg-ss-cancelling/15 text-ss-cancelling',
  }
  const tone = subagents > 0 ? 'bg-accent/15 text-accent' : (tagTone[status] ?? 'bg-accent/15 text-accent')
  return (
    <span data-testid={subagents > 0 ? 'subagent-badge' : 'running-tag'} className={`inline-flex shrink-0 items-center gap-1 rounded-full px-1.5 text-[10px] leading-4 ${tone}`}>
      <span aria-hidden="true" className={`size-2 shrink-0 rounded-full ${subagents <= 0 && status === 'waiting_user' ? 'bg-current animate-pulse' : 'animate-spin border-[1.5px] border-line-strong border-t-current'}`} />
      {subagents > 0 ? `${subagents} sous-agent${subagents > 1 ? 's' : ''}` : status === 'waiting_user' ? 'À répondre' : 'En cours'}
    </span>
  )
}

function SessionGlyph({ status }: { status: string }) {
  const view = sessionStateView(status)
  if (status === 'failed' || status === 'cancelled' || status === 'orphaned' || status === 'exited') {
    return <Icon name="x" size={12} className={view.cls} />
  }
  if (status === 'done') {
    return <Icon name="check" size={12} className={view.cls} />
  }
  if (status === 'idle') {
    return <span aria-hidden="true" className="size-2 shrink-0 rounded-full bg-ink-faint" />
  }
  if (status === 'running' || status === 'starting' || status === 'queued' || status === 'cancelling' || status === 'waiting_user') {
    return <span aria-hidden="true" className={`size-2 shrink-0 rounded-full bg-current ${view.cls} ${view.live ? 'animate-pulse' : ''}`} />
  }
  return <span aria-hidden="true" className="size-2 shrink-0 rounded-full border-[1.5px] border-ink-faint" />
}

const LINK =
  'group relative flex h-[30px] items-center gap-2 rounded-sm px-2 text-ink-muted transition-colors hover:bg-card hover:text-ink'
const ACTIVE = { className: 'bg-raised text-ink font-semibold [&_.nav-dot]:opacity-100 [&_svg]:text-ink' }

function Badge({ kind, collapsed }: { kind: NavItem['badge']; collapsed: boolean }) {
  if (!kind) return null
  const className = collapsed ? 'absolute -right-1 -top-1 scale-90' : 'ml-auto'
  return kind === 'inbox' ? <InboxBadge className={className} /> : <MemoryBadge className={className} />
}

function NavRow({ item, collapsed }: { item: NavItem; collapsed: boolean }) {
  const client = useQueryClient()
  return (
    <li>
      <Link
        to={item.to}
        {...prefetchProps(item.to, client)}
        className={`${LINK} ${collapsed ? 'w-10 justify-center px-0 pointer-coarse:w-11 pointer-coarse:min-h-11' : ''}`}
        activeProps={ACTIVE}
        activeOptions={{ exact: item.to === '/' }}
        title={collapsed ? item.label : undefined}
        aria-label={collapsed ? item.label : undefined}
      >
        <Icon name={item.icon} size={16} className="text-ink-faint" />
        {collapsed ? null : <span className="truncate">{item.label}</span>}
        <Badge kind={item.badge} collapsed={collapsed} />
        {collapsed ? null : <span aria-hidden="true" className="nav-dot ml-1 size-1.5 shrink-0 rounded-full bg-accent opacity-0" />}
      </Link>
    </li>
  )
}

/** One foldable section of the session list (header = chevron + label + count), shared by the date, status and project modes. */
function SessionSection({ label, count, folded, railMode, onToggle, children, actions, draggable, dragging, onDragStart, onDragEnd, onDragOver, onDrop, look, onAppearance, onAdd, popover }: {
  label: string
  count: number
  folded: boolean
  railMode: boolean
  onToggle: () => void
  children: ReactNode
  actions?: ReactNode
  draggable?: boolean
  dragging?: boolean
  onDragStart?: () => void
  onDragEnd?: () => void
  onDragOver?: (event: DragEvent) => void
  onDrop?: () => void
  /** Project colour and icon, with the handler that opens their popover (right-click or `…` button). */
  look?: SessionAppearance | undefined
  onAppearance?: () => void
  /** « + »: starts a conversation in this project. */
  onAdd?: () => void
  popover?: ReactNode
}) {
  const tint = look?.color ? SESSION_COLORS[look.color] : undefined
  const glyph = look?.icon && SESSION_ICONS.includes(look.icon as IconName) ? <Icon name={look.icon as IconName} size={12} className="shrink-0 not-italic" /> : null
  return (
    <div onDragOver={onDragOver as React.DragEventHandler | undefined} onDrop={onDrop}>
      {railMode ? null : (
        <div
          draggable={draggable}
          onDragStart={onDragStart}
          onDragEnd={onDragEnd}
          onContextMenu={onAppearance ? (event) => { event.preventDefault(); onAppearance() } : undefined}
          style={tint ? { color: tint } : undefined}
          className={`group/project mt-1 flex h-6 items-center gap-1 px-1 text-[13.5px] font-semibold ${tint ? '' : 'text-ink-faint hover:text-ink'} ${draggable ? 'cursor-grab' : ''} ${dragging ? 'opacity-50' : ''}`}
        >
          <button type="button" aria-expanded={!folded} aria-label={`${label}, ${count}`} onClick={onToggle} className="flex min-w-0 flex-1 items-center gap-1.5 text-left">
            <Icon name={folded ? 'chevronRight' : 'chevronDown'} size={12} className="shrink-0 not-italic" />
            {glyph}
            <span className="truncate">{label}</span>
            <span className="font-sans text-[11px] not-italic tabular-nums">{count}</span>
          </button>
          {actions || onAppearance || onAdd ? (
            <span className="flex opacity-0 group-hover/project:opacity-100 focus-within:opacity-100">
              {onAdd ? (
                <button type="button" aria-label={`Nouvelle conversation dans ${label}`} title="Nouvelle conversation" onClick={onAdd} className="grid size-5 place-items-center rounded-sm not-italic hover:bg-raised hover:text-ink">
                  <Icon name="plus" size={11} />
                </button>
              ) : null}
              {onAppearance ? (
                <button type="button" aria-label={`Apparence du projet ${label}`} title="Apparence" onClick={onAppearance} className="grid size-5 place-items-center rounded-sm not-italic hover:bg-raised hover:text-ink">
                  <Icon name="art" size={11} />
                </button>
              ) : null}
              {actions}
            </span>
          ) : null}
          {popover}
        </div>
      )}
      {folded && !railMode ? null : children}
    </div>
  )
}

/** Unified desktop sidebar: logo, project, search, Pilotage & Projet nav, extensible Sessions list, Settings & daemon. */
export function Sidebar({ onSearch }: { onSearch: () => void }) {
  const [manualCollapsed, setManualCollapsed] = useState(readCollapsed)
  const isTablet = useIsTablet()
  const collapsed = manualCollapsed || isTablet
  const [filter, setFilter] = useState('')
  const [dragWidth, setDragWidth] = useState<number | null>(null)
  const [creating, setCreating] = useState(false)
  const [creatingIn, setCreatingIn] = useState<string | null>(null)
  const [moreOpen, setMoreOpen] = useState(false)
  const [appearanceFor, setAppearanceFor] = useState<string | null>(null)
  const [menuFor, setMenuFor] = useState<string | null>(null)
  const [editingId, setEditingId] = useState<string | null>(null)
  const [dragProject, setDragProject] = useState<string | null>(null)
  const rename = useRenameSession()
  const [hover, setHover] = useState<{ item: SessionItem; title: string; rect: DOMRect } | null>(null)
  const hoverTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const hideHover = () => {
    clearTimeout(hoverTimer.current)
    setHover(null)
  }
  const showHover = (item: SessionItem, title: string, el: HTMLElement) => {
    clearTimeout(hoverTimer.current)
    hoverTimer.current = setTimeout(() => setHover({ item, title, rect: el.getBoundingClientRect() }), 250)
  }
  useEffect(() => () => clearTimeout(hoverTimer.current), [])
  const prefs = useUiPrefs()
  const mode = prefs.sessionGroupMode
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const pathname = useRouterState({ select: (state) => state.location.pathname })
  const ws = useWorkspace()
  const dateBucketMs = useTicker((now) => (mode === 'date' ? Math.floor(now / 60_000) * 60_000 : 0))
  const projects = useProjects().data ?? EMPTY
  const allChats = useChatSessions().data ?? EMPTY
  const remotes = useRemoteSessions().data ?? EMPTY
  const daemonTerminals = useDaemonTerminals().data ?? EMPTY
  const providerSessions = useProviderSessions()
  const metas = useMemo(() => loadMetas(), [])

  useEffect(() => {
    hydrateSessionAppearance(allChats)
  }, [allChats])

  const sessionAction = useMutation({
    retry: false,
    mutationFn: async ({ id, action }: { id: string; action: 'archive' | 'delete' }) =>
      action === 'archive' ? apiSend('PATCH', `/sessions/${encodeURIComponent(id)}`, { archived: true }) : apiSend('DELETE', `/sessions/${encodeURIComponent(id)}`),
    onSuccess: (_data, { id }) => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.sessions })
      if (pathname === `/sessions/${id}`) void navigate({ to: '/sessions' })
    },
  })

  const resume = useMutation({
    retry: false,
    mutationFn: async (target: ProviderSession) =>
      daemonTerminals.find((t) => t.alive && (t.providerSessionId === target.id || t.claudeSessionId === target.id)) ?? (await resumeProviderSession(target)),
    onSuccess: (term) => {
      void queryClient.invalidateQueries({ queryKey: terminalKeys.all })
      openSessionInWorkspace(`term:${term.id}`)
      void navigate({ to: '/sessions' })
    },
  })

  const openItem = (id: string, event?: React.MouseEvent) => {
    if (IS_DESK && event && !id.startsWith('term:') && (event.ctrlKey || event.metaKey || event.button === 1)) {
      requestOpenTab(`/sessions/${id}`)
      return
    }
    openSessionInWorkspace(id)
    if (id.startsWith('term:')) {
      if (pathname !== '/sessions') void navigate({ to: '/sessions' })
    } else void navigate({ to: '/sessions/$id', params: { id } })
  }

  const projectNames = useMemo(() => new Map(projects.map((p) => [p.id, p.name])), [projects])
  const q = filter.trim().toLowerCase()

  const { allItems, pastExternal } = useMemo(() => {
    const unified = buildSessionList(
      allChats.filter((chat) => !chat.archived),
      remotes,
      projectNames,
    )
    const nameOf = (item: SessionItem) =>
      item.kind === 'chat' ? item.chat.title || metas[item.id]?.title || item.chat.prompt || item.id : item.remote.name
    const providerOf = (item: SessionItem) => (item.kind === 'chat' ? item.chat.provider ?? '' : 'remote')
    const matchesFilter = (item: SessionItem) =>
      !q || nameOf(item).toLowerCase().includes(q) || providerOf(item).toLowerCase().includes(q) || item.projectName.toLowerCase().includes(q)
    const external = (providerSessions.data ?? [])
      .filter((p) => !q || [p.firstPrompt, p.provider, p.cwd].some((v) => v.toLowerCase().includes(q)))
      .sort((a, b) => b.modified.localeCompare(a.modified))
      .slice(0, PAST_LIMIT)
    return { allItems: unified.filter(matchesFilter), pastExternal: external }
  }, [allChats, remotes, projectNames, metas, q, providerSessions.data])

  const filteredTerminals = useMemo(() => {
    if (!IS_DESK) return []
    return daemonTerminals.filter((t) => !q || t.title.toLowerCase().includes(q) || (t.provider ?? '').toLowerCase().includes(q))
  }, [daemonTerminals, q])

  const projectIds = useMemo(() => orderProjects([...new Set(allItems.map((item) => item.projectId))], prefs.projectOrder), [allItems, prefs.projectOrder])
  const sections = useMemo((): SessionSectionData[] => {
    if (mode === 'date') return groupByDate(allItems, dateBucketMs)
    if (mode === 'status') return groupByStatus(allItems)
    return projectIds.map((id) => {
      const items = allItems.filter((item) => item.projectId === id)
      return { key: `project:${id}`, label: items[0]?.projectName || 'Sans projet', items }
    })
  }, [mode, allItems, dateBucketMs, projectIds])
  // Provider sessions of the PC that can be resumed: listed in « Plus ancien » (date mode), else in their own section.
  const externalKey = mode === 'date' ? 'date:older' : 'external'
  const shownSections = useMemo(() => {
    if (pastExternal.length === 0 || sections.some((section) => section.key === externalKey)) return sections
    return [...sections, { key: externalKey, label: mode === 'date' ? 'Plus ancien' : 'Sessions du PC', items: [] }]
  }, [sections, pastExternal.length, externalKey, mode])
  const isFolded = (key: string) => (q.length > 0 ? false : (prefs.collapsedSections[key] ?? (key === 'date:older' || key === 'external')))

  const totalSessions = allItems.length + filteredTerminals.length + pastExternal.length

  const toggle = () => {
    setManualCollapsed((value) => {
      writeCollapsed(!value)
      return !value
    })
  }

  const renderSessionRow = (item: SessionItem) => {
    const title = item.kind === 'chat' ? item.chat.title || metas[item.id]?.title || item.chat.prompt || item.id : item.remote.name
    const status = item.kind === 'chat' ? item.chat.status : item.remote.status
    const meta = item.kind === 'chat' ? [modelLabel(item.chat.model), item.chat.workspace?.branch].filter(Boolean).join(' · ') : 'remote'
    const isCurrent = pathname === `/sessions/${item.id}` || (pathname === '/sessions' && ws.activeId === item.id)
    const look = prefs.sessionAppearance[item.id]
    const subagents = item.kind === 'chat' ? item.chat.activeSubagents ?? 0 : 0
    const colorName = look?.color ?? prefs.projectAppearance[item.projectId]?.color
    const tint = colorName ? SESSION_COLORS[colorName] : undefined
    const glyph = look?.icon && SESSION_ICONS.includes(look.icon as IconName) ? <Icon name={look.icon as IconName} size={12} style={tint ? { color: tint } : undefined} className={tint ? '' : 'text-ink-muted'} /> : <SessionGlyph status={status} />
    const hoverProps = {
      onMouseEnter: (event: React.MouseEvent<HTMLElement>) => showHover(item, title, event.currentTarget),
      onMouseLeave: hideHover,
      onFocus: (event: React.FocusEvent<HTMLElement>) => showHover(item, title, event.currentTarget),
      onBlur: hideHover,
      onClickCapture: hideHover,
    }
    if (collapsed) {
      return (
        <div
          key={item.id}
          className="relative"
          {...hoverProps}
          onContextMenu={(event) => {
            event.preventDefault()
            hideHover()
            if (item.kind === 'chat') setMenuFor(item.id)
          }}
        >
          <button
            type="button"
            title={title}
            aria-label={title}
            aria-current={isCurrent ? 'true' : undefined}
            onClick={(event) => openItem(item.id, event)}
            onAuxClick={(event) => event.button === 1 && openItem(item.id, event)}
            className={`flex h-[30px] w-10 items-center justify-center rounded-sm hover:bg-card pointer-coarse:w-11 pointer-coarse:min-h-11 ${isCurrent ? 'bg-raised' : ''}`}
            style={tint ? { boxShadow: `inset 2px 0 0 ${tint}` } : undefined}
          >
            {glyph}
          </button>
          <SubagentBadge count={subagents} corner />
          {menuFor === item.id ? (
            <SessionMenu
              onClose={() => setMenuFor(null)}
              onAppearance={() => setAppearanceFor(item.id)}
              onArchive={() => sessionAction.mutate({ id: item.id, action: 'archive' })}
              onDelete={() => {
                if (window.confirm(`Supprimer « ${title} » définitivement ?`)) sessionAction.mutate({ id: item.id, action: 'delete' })
              }}
            />
          ) : null}
          {appearanceFor === item.id ? <AppearancePopover id={item.id} onClose={() => setAppearanceFor(null)} /> : null}
        </div>
      )
    }
    if (editingId === item.id && item.kind === 'chat') {
      return (
        <div
          key={item.id}
          className="grid min-h-[42px] w-full grid-cols-[14px_minmax(0,1fr)] items-center gap-x-2 rounded-sm bg-raised px-2 py-1.5"
          style={tint ? { boxShadow: `inset 2px 0 0 ${tint}` } : undefined}
        >
          <span className="flex items-center justify-center">{glyph}</span>
          <SessionTitleInput
            value={title}
            className="w-full"
            onCommit={(next) => {
              setEditingId(null)
              rename.mutate({ id: item.id, title: next })
            }}
            onCancel={() => setEditingId(null)}
          />
        </div>
      )
    }
    return (
      <div key={item.id} className="group/row relative" {...hoverProps} onContextMenu={(event) => {
        event.preventDefault()
        hideHover()
        if (item.kind === 'chat') setMenuFor(item.id)
      }}>
        <button
          type="button"
          title={title}
          aria-current={isCurrent ? 'true' : undefined}
          onClick={(event) => openItem(item.id, event)}
            onAuxClick={(event) => event.button === 1 && openItem(item.id, event)}
          className={`grid min-h-[42px] w-full grid-cols-[14px_minmax(0,1fr)] items-start gap-x-2 rounded-sm px-2 py-1.5 text-left hover:bg-card ${isCurrent ? 'bg-raised font-semibold' : ''}`}
          style={tint ? { boxShadow: `inset 2px 0 0 ${tint}` } : undefined}
        >
          <span className="mt-1 flex items-center justify-center">{glyph}</span>
          <span className="min-w-0">
            <span
              className="block truncate text-[13.5px] leading-snug text-ink"
              onDoubleClick={
                item.kind === 'chat'
                  ? (event) => {
                      event.preventDefault()
                      event.stopPropagation()
                      hideHover()
                      setEditingId(item.id)
                    }
                  : undefined
              }
            >
              {title}
            </span>
            <span className="flex items-center gap-2 font-mono text-[10.5px] leading-tight text-ink-faint">
              {meta ? <span className="truncate">{meta}</span> : null}
              <StatusTag subagents={subagents} status={status} />
              <span className="ml-auto shrink-0"><ShortAge ms={item.at} /></span>
            </span>
          </span>
        </button>
        <button
          type="button"
          aria-label={`Actions de ${title}`}
          title="Actions"
          onClick={() => setMenuFor(menuFor === item.id ? null : item.id)}
          className="absolute top-1 right-1 grid size-5 place-items-center rounded-sm text-ink-faint opacity-0 hover:bg-raised hover:text-ink focus:opacity-100 group-hover/row:opacity-100"
        >
          <Icon name="dots" size={12} />
        </button>
        {menuFor === item.id ? (
          <SessionMenu
            onClose={() => setMenuFor(null)}
            onRename={
              item.kind === 'chat'
                ? () => {
                    hideHover()
                    setEditingId(item.id)
                  }
                : undefined
            }
            onAppearance={() => setAppearanceFor(item.id)}
            onArchive={() => sessionAction.mutate({ id: item.id, action: 'archive' })}
            onDelete={() => {
              if (window.confirm(`Supprimer « ${title} » définitivement ?`)) sessionAction.mutate({ id: item.id, action: 'delete' })
            }}
          />
        ) : null}
        {appearanceFor === item.id ? <AppearancePopover id={item.id} onClose={() => setAppearanceFor(null)} /> : null}
      </div>
    )
  }

  const renderTerminal = (term: (typeof filteredTerminals)[number]) => {
      const tabId = `term:${term.id}`
      const isCurrent = pathname === '/sessions' && ws.activeId === tabId
      if (collapsed) {
        return (
          <button
            key={tabId}
            type="button"
            title={term.title}
            aria-label={term.title}
            aria-current={isCurrent ? 'true' : undefined}
            onClick={() => openItem(tabId)}
            className={`flex h-[30px] w-10 items-center justify-center rounded-sm hover:bg-card pointer-coarse:w-11 pointer-coarse:min-h-11 ${isCurrent ? 'bg-raised' : ''}`}
          >
            <Icon name="terminal" size={12} className="text-ink-muted" />
          </button>
        )
      }
      return (
        <button
          key={tabId}
          type="button"
          title={term.title}
          aria-current={isCurrent ? 'true' : undefined}
          onClick={() => openItem(tabId)}
          className={`grid min-h-[42px] w-full grid-cols-[14px_minmax(0,1fr)] items-start gap-x-2 rounded-sm px-2 py-1.5 text-left hover:bg-card ${isCurrent ? 'bg-raised font-semibold' : ''}`}
        >
          <span className="mt-1 flex items-center justify-center">
            <Icon name="terminal" size={12} className="text-ink-muted" />
          </span>
          <span className="min-w-0">
            <span className="block truncate font-mono text-xs leading-snug text-ink">{term.title}</span>
            <span className="flex items-center gap-2 font-mono text-[10.5px] leading-tight text-ink-faint">
              <span className="truncate">{term.provider ? providerName(term.provider) : 'local'}</span>
              <span className="ml-auto shrink-0">{term.startedAt ? <ShortAge ms={Date.parse(term.startedAt)} /> : ''}</span>
            </span>
          </span>
        </button>
      )
  }

  const renderExternal = (p: ProviderSession) => {
        const label = p.firstPrompt || p.id
        return (
          <button
            key={`${p.provider}:${p.id}`}
            type="button"
            title={label}
            disabled={resume.isPending}
            onClick={() => resume.mutate(p)}
            className="grid min-h-[42px] w-full grid-cols-[14px_minmax(0,1fr)] items-start gap-x-2 rounded-sm px-2 py-1.5 text-left hover:bg-card"
          >
            <span className="mt-1 flex items-center justify-center">
              <SessionGlyph status="done" />
            </span>
            <span className="min-w-0">
              <span className="block truncate text-[13.5px] leading-snug text-ink">{label}</span>
              <span className="flex items-center gap-2 font-mono text-[10.5px] leading-tight text-ink-faint">
                {p.gitBranch ? <span className="truncate">{p.gitBranch}</span> : null}
                <span className="ml-auto shrink-0"><ShortAge ms={Date.parse(p.modified)} /></span>
              </span>
            </span>
          </button>
        )
  }

  return (
    <nav
      className={`sb-binding relative flex shrink-0 flex-col border-r border-line bg-panel ${collapsed ? 'w-14 items-center px-1.5 py-2.5' : 'py-2.5 pr-2 pl-2.5'}`}
      style={collapsed ? undefined : { width: dragWidth ?? prefs.sidebarWidth }}
      aria-label="Navigation"
      data-collapsed={collapsed}
    >
      {collapsed ? null : (
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label="Redimensionner la barre latérale"
          aria-valuemin={SIDEBAR_MIN}
          aria-valuemax={SIDEBAR_MAX}
          aria-valuenow={dragWidth ?? prefs.sidebarWidth}
          tabIndex={0}
          onKeyDown={(event) => {
            if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') setSidebarWidth(prefs.sidebarWidth + (event.key === 'ArrowRight' ? 16 : -16))
          }}
          onPointerDown={(event) => {
            event.preventDefault()
            const target = event.currentTarget
            target.setPointerCapture?.(event.pointerId)
            const startX = event.clientX
            const startWidth = prefs.sidebarWidth
            let last = startWidth
            const move = (e: PointerEvent) => {
              last = clampSidebarWidth(startWidth + e.clientX - startX)
              setDragWidth(last)
            }
            const up = (e: PointerEvent) => {
              window.removeEventListener('pointermove', move)
              window.removeEventListener('pointerup', up)
              window.removeEventListener('pointercancel', up)
              if (target.hasPointerCapture?.(e.pointerId)) target.releasePointerCapture(e.pointerId)
              setSidebarWidth(last)
              setDragWidth(null)
            }
            window.addEventListener('pointermove', move)
            window.addEventListener('pointerup', up)
            window.addEventListener('pointercancel', up)
          }}
          className="absolute top-0 right-0 z-30 h-full w-2 translate-x-1/2 cursor-col-resize hover:bg-accent/40 focus-visible:bg-accent/40"
        />
      )}
      <div className={`flex h-7 items-center gap-2 ${collapsed ? 'justify-center' : 'px-1.5'}`}>
        <img src={`${import.meta.env.BASE_URL}favicon.svg`} alt="" width={18} height={18} aria-hidden="true" className="shrink-0 [image-rendering:pixelated]" />
        {collapsed ? null : (
          <>
            <span className="font-pixel text-sm font-medium tracking-[0.04em] text-ink">AIDP</span>
            <span className="flex-1" />
            <button
              type="button"
              onClick={toggle}
              aria-pressed={collapsed}
              aria-label="Replier la navigation"
              title="Replier la navigation"
              className="grid size-6 place-items-center rounded-sm text-ink-faint hover:bg-raised hover:text-ink"
            >
              <Icon name="panel" size={14} />
            </button>
          </>
        )}
      </div>

      {collapsed ? null : (
        <div className="my-1">
          <ProjectSelector />
        </div>
      )}

      <div className={`flex items-center gap-1 ${collapsed ? 'mt-2 flex-col' : ''}`}>
        <button
          type="button"
          className={`flex h-7 items-center gap-2 rounded-sm border border-line text-ink-faint hover:border-line-strong hover:text-ink-muted ${collapsed ? 'w-10 justify-center px-0 pointer-coarse:w-11 pointer-coarse:min-h-11' : 'min-w-0 flex-1 px-2'}`}
          onClick={onSearch}
          title="Rechercher ou agir (Ctrl K)"
          aria-label="Rechercher ou agir"
        >
          <Icon name="search" size={14} />
          {collapsed ? null : (
            <>
              <span className="flex-1 truncate text-left text-xs">Rechercher</span>
              <kbd aria-hidden="true">Ctrl K</kbd>
            </>
          )}
        </button>
        <Link
          to="/search"
          title="Recherche plein texte des sessions (Ctrl Maj F)"
          aria-label="Recherche plein texte des sessions"
          activeProps={{ className: 'border-accent bg-raised text-ink' }}
          className={`flex h-7 shrink-0 items-center justify-center rounded-sm border border-line text-ink-faint hover:border-line-strong hover:text-ink ${collapsed ? 'w-10 pointer-coarse:w-11 pointer-coarse:min-h-11' : 'w-7'}`}
        >
          <Icon name="unified" size={13} />
        </Link>
      </div>

      <div className={`mt-2 flex flex-col gap-1 ${collapsed ? 'items-center' : ''}`}>
        <ul className="flex flex-col">
          {SIDEBAR_PRIMARY_ITEMS.map((item) => (
            <NavRow key={item.to} item={item} collapsed={collapsed} />
          ))}
        </ul>
        <button
          type="button"
          onClick={() => setCreating(true)}
          aria-label="Nouvelle conversation"
          title="Nouvelle conversation"
          className={`flex h-[30px] items-center justify-center rounded-sm bg-accent text-on-accent hover:brightness-105 ${collapsed ? 'w-10 pointer-coarse:w-11 pointer-coarse:min-h-11' : 'w-[30px] self-start pointer-coarse:size-11'}`}
        >
          <Icon name="plus" size={14} />
        </button>
        <button
          type="button"
          aria-expanded={moreOpen}
          aria-controls="sidebar-more"
          onClick={() => setMoreOpen((value) => !value)}
          title="Plus d'options"
          aria-label={collapsed ? "Plus d'options" : undefined}
          className={`flex h-[30px] items-center gap-2 rounded-sm text-ink-muted hover:bg-card hover:text-ink ${collapsed ? 'w-10 justify-center pointer-coarse:w-11 pointer-coarse:min-h-11' : 'px-2'}`}
        >
          <Icon name={collapsed ? 'dots' : moreOpen ? 'chevronDown' : 'chevronRight'} size={16} className="text-ink-faint" />
          {collapsed ? null : <span className="truncate">Plus d'options</span>}
        </button>
        {moreOpen ? (
          <ul id="sidebar-more" className="flex flex-col">
            {SIDEBAR_MORE_ITEMS.map((item) => (
              <NavRow key={item.to} item={item} collapsed={collapsed} />
            ))}
          </ul>
        ) : null}
      </div>

      <section
        aria-label="Sessions"
        className={`mt-2 flex min-h-0 flex-1 flex-col border-t border-dotted border-line-strong pt-1 ${collapsed ? 'w-full items-center' : ''}`}
      >
        {collapsed ? null : (
          <>
            <div className="flex h-[26px] items-center gap-1.5 px-1 pl-2 font-semibold text-ink">
              <Link to="/sessions" className="hover:text-accent">
                Sessions
              </Link>
              <span className="font-sans text-xs font-medium text-ink-faint tabular-nums">{totalSessions}</span>
              <span className="flex-1" />
              <div role="group" aria-label="Groupement des sessions" className="inline-flex rounded-sm border border-line p-px text-[11px] font-medium">
                {(['date', 'status', 'project'] as const).map((m) => (
                  <button
                    key={m}
                    type="button"
                    aria-pressed={mode === m}
                    onClick={() => setSessionGroupMode(m)}
                    className={`rounded-xs px-1.5 py-0.5 ${mode === m ? 'bg-raised text-ink' : 'text-ink-faint hover:text-ink'}`}
                  >
                    {m === 'date' ? 'Date' : m === 'status' ? 'Statut' : 'Projet'}
                  </button>
                ))}
              </div>
            </div>
            <label className="mb-0.5 flex h-[26px] items-center gap-2 border-b border-line px-2 text-[12.5px] text-ink-faint">
              <Icon name="filter" size={13} />
              <input
                type="search"
                aria-label="Filtrer les sessions"
                placeholder="Filtrer…"
                value={filter}
                onChange={(event) => setFilter(event.target.value)}
                className="min-w-0 flex-1 bg-transparent text-[12.5px] text-ink outline-none placeholder:text-ink-faint"
              />
            </label>
          </>
        )}

        <div className={`min-h-0 flex-1 overflow-y-auto ${collapsed ? 'flex flex-col items-center' : '-mr-1 pr-1'}`}>
          {resume.isError && !collapsed ? (
            <p className="px-2 py-1 text-xs text-err" role="alert">
              Reprise impossible : {resume.error.message}
            </p>
          ) : null}
          {shownSections.map((section, index) => {
            const isProject = section.key.startsWith('project:')
            const isExternal = section.key === externalKey
            const count = section.items.length + (isExternal ? pastExternal.length : 0)
            return (
              <SessionSection
                key={section.key}
                label={section.label}
                count={count}
                folded={isFolded(section.key)}
                railMode={collapsed}
                onToggle={() => setSectionFolded(section.key, !isFolded(section.key))}
                {...(isProject
                  ? {
                      draggable: true,
                      dragging: dragProject === section.key,
                      onDragStart: () => setDragProject(section.key),
                      onDragEnd: () => setDragProject(null),
                      onDragOver: (event: DragEvent) => dragProject !== null && event.preventDefault(),
                      onDrop: () => {
                        const from = dragProject?.slice('project:'.length)
                        const to = section.key.slice('project:'.length)
                        if (from !== undefined && from !== to) setProjectOrder(moveProject(projectIds, from, to))
                        setDragProject(null)
                      },
                      look: prefs.projectAppearance[section.key.slice(8)],
                      onAppearance: () => setAppearanceFor(section.key),
                      onAdd: () => setCreatingIn(section.key.slice(8)),
                      popover: appearanceFor === section.key ? <AppearancePopover id={section.key.slice(8)} scope="project" sessionIds={section.items.map((item) => item.id)} onClose={() => setAppearanceFor(null)} /> : null,
                      actions: (
                        <>
                          <button type="button" aria-label={`Monter le projet ${section.label}`} disabled={index === 0} onClick={() => setProjectOrder(shiftProject(projectIds, section.key.slice(8), -1))} className="grid size-5 place-items-center rounded-sm not-italic hover:bg-raised hover:text-ink disabled:opacity-30">
                            <Icon name="arrowUp" size={11} />
                          </button>
                          <button type="button" aria-label={`Descendre le projet ${section.label}`} disabled={index === shownSections.length - 1} onClick={() => setProjectOrder(shiftProject(projectIds, section.key.slice(8), 1))} className="grid size-5 place-items-center rounded-sm not-italic hover:bg-raised hover:text-ink disabled:opacity-30">
                            <Icon name="arrowUp" size={11} className="rotate-180" />
                          </button>
                        </>
                      ),
                    }
                  : {})}
              >
                {section.items.map(renderSessionRow)}
                {isExternal ? pastExternal.map(renderExternal) : null}
              </SessionSection>
            )
          })}
          {IS_DESK && filteredTerminals.length > 0 ? (
            <SessionSection label="Terminaux" count={filteredTerminals.length} folded={isFolded('terminals')} railMode={collapsed} onToggle={() => setSectionFolded('terminals', !isFolded('terminals'))}>
              {filteredTerminals.map(renderTerminal)}
            </SessionSection>
          ) : null}
        </div>
      </section>

      <div className={`mt-1.5 flex flex-col gap-0.5 border-t border-dotted border-line-strong pt-1.5 text-xs ${collapsed ? 'items-center' : ''}`}>
        {collapsed ? (
          <button
            type="button"
            className="flex h-[30px] w-10 items-center justify-center rounded-sm text-ink-faint hover:bg-card hover:text-ink pointer-coarse:w-11 pointer-coarse:min-h-11"
            onClick={toggle}
            aria-pressed={collapsed}
            aria-label="Déplier la navigation"
            title="Déplier la navigation"
          >
            <Icon name="panel" size={15} />
          </button>
        ) : (
          <DaemonIndicator className="h-6 px-2 text-xs" />
        )}
      </div>

      {creating || creatingIn !== null ? (
        <Suspense fallback={null}>
          <NewConversationDialog
            initialProjectId={creatingIn ?? undefined}
            onClose={() => {
              setCreating(false)
              setCreatingIn(null)
            }}
          />
        </Suspense>
      ) : null}
      {hover && menuFor === null && appearanceFor === null && editingId === null ? <SessionHoverCard item={hover.item} title={hover.title} rect={hover.rect} /> : null}
    </nav>
  )
}
