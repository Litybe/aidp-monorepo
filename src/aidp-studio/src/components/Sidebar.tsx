import { useMutation, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate, useRouterState } from '@tanstack/react-router'
import { lazy, Suspense, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type RefObject } from 'react'
import { IS_DESK } from '../api/base'
import { useChatSessions, useRemoteSessions } from '../api/f1queries'
import { apiSend } from '../api/send'
import { queryKeys, useProjects } from '../api/queries'
import { resumeProviderSession, terminalKeys, useDaemonTerminals, useProviderSessions, type ProviderSession } from '../api/terminals'
import { hydrateSessionAppearance, moveProject, orderProjects, setProjectOrder, setSessionAppearance, setSessionGroupMode, shiftProject, syncUiPrefs, useUiPrefs } from '../api/uiPrefs'
import { prefetchProps } from '../pages/prefetchProps'
import { buildSessionList, type SessionItem } from '../pages/sessions/sessionList'
import { loadMetas, openSessionInWorkspace, useWorkspace } from '../pages/sessions/sessionMeta'
import { useIsTablet } from '../lib/media'
import { providerName } from '../lib/providerLabel'
import { useTicker } from '../realtime/context'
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
function useAnchoredPlacement(root: RefObject<HTMLDivElement | null>): CSSProperties {
  const [style, setStyle] = useState<CSSProperties>({ position: 'fixed', visibility: 'hidden' })
  useLayoutEffect(() => {
    const el = root.current
    const anchor = el?.parentElement
    if (!el || !anchor) return
    const a = anchor.getBoundingClientRect()
    const left = a.right - el.offsetWidth >= 8 ? a.right - el.offsetWidth : a.right + 4
    const below = a.bottom + 4
    const top = below + el.offsetHeight <= window.innerHeight - 8 ? below : Math.max(8, window.innerHeight - el.offsetHeight - 8)
    setStyle({ position: 'fixed', top, left })
  }, [root])
  return style
}

/** Small popover: pick the colour and the icon of a session. */
function AppearancePopover({ sessionId, onClose }: { sessionId: string; onClose: () => void }) {
  const root = useRef<HTMLDivElement>(null)
  const appearance = useUiPrefs().sessionAppearance[sessionId] ?? {}
  const placement = useAnchoredPlacement(root)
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
  }, [onClose])
  return (
    <div ref={root} role="dialog" aria-label="Apparence de la session" style={placement} className="z-40 w-48 rounded-card border border-line-strong bg-card p-2 shadow-[var(--shadow-popover)]">
      <div className="px-0.5 pb-1 text-[10px] uppercase text-ink-faint">Couleur</div>
      <div className="flex flex-wrap gap-1.5">
        {Object.entries(SESSION_COLORS).map(([name, hex]) => (
          <button
            key={name}
            type="button"
            aria-label={`Couleur ${name}`}
            aria-pressed={appearance.color === name}
            onClick={() => setSessionAppearance(sessionId, { ...appearance, color: appearance.color === name ? undefined : name })}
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
            onClick={() => setSessionAppearance(sessionId, { ...appearance, icon: appearance.icon === name ? undefined : name })}
            className={`grid size-7 place-items-center rounded-sm text-ink-muted hover:bg-raised hover:text-ink ${appearance.icon === name ? 'bg-raised text-ink' : ''}`}
          >
            <Icon name={name} size={14} />
          </button>
        ))}
      </div>
      <button type="button" onClick={() => setSessionAppearance(sessionId, {})} className="mt-2 w-full rounded-sm px-1 py-1 text-left text-xs text-ink-faint hover:bg-raised hover:text-ink">
        Réinitialiser
      </button>
    </div>
  )
}

/** Right-click / `…` menu of a session: appearance, archive, delete. */
function SessionMenu({ onClose, onAppearance, onArchive, onDelete }: { onClose: () => void; onAppearance: () => void; onArchive: () => void; onDelete: () => void }) {
  const root = useRef<HTMLDivElement>(null)
  const placement = useAnchoredPlacement(root)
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
  }, [onClose])
  const item = 'block w-full rounded-sm px-2 py-1 text-left text-xs hover:bg-raised'
  const run = (action: () => void) => () => {
    onClose()
    action()
  }
  return (
    <div ref={root} role="menu" aria-label="Actions de la session" style={placement} className="z-40 w-40 rounded-card border border-line-strong bg-card p-1 shadow-[var(--shadow-popover)]">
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

function dayBucket(atMs: number, todayStart: number, yesterdayStart: number): 'today' | 'yesterday' | 'older' {
  if (atMs >= todayStart) return 'today'
  if (atMs >= yesterdayStart) return 'yesterday'
  return 'older'
}

function SessionGlyph({ status }: { status: string }) {
  if (status === 'failed' || status === 'cancelled' || status === 'orphaned' || status === 'exited') {
    return <Icon name="x" size={12} className="text-err" />
  }
  if (status === 'done') {
    return <Icon name="check" size={12} className="text-ok" />
  }
  if (status === 'running' || status === 'starting' || status === 'queued' || status === 'cancelling') {
    return <span aria-hidden="true" className="size-2 shrink-0 rounded-full bg-accent animate-pulse" />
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

/** Unified desktop sidebar: logo, project, search, Pilotage & Projet nav, extensible Sessions list, Settings & daemon. */
export function Sidebar({ onSearch }: { onSearch: () => void }) {
  const [manualCollapsed, setManualCollapsed] = useState(readCollapsed)
  const isTablet = useIsTablet()
  const collapsed = manualCollapsed || isTablet
  const [filter, setFilter] = useState('')
  const [olderOpen, setOlderOpen] = useState(false)
  const [creating, setCreating] = useState(false)
  const [moreOpen, setMoreOpen] = useState(false)
  const [appearanceFor, setAppearanceFor] = useState<string | null>(null)
  const [menuFor, setMenuFor] = useState<string | null>(null)
  const [dragProject, setDragProject] = useState<string | null>(null)
  const prefs = useUiPrefs()
  const byProject = prefs.sessionGroupMode === 'project'
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const pathname = useRouterState({ select: (state) => state.location.pathname })
  const ws = useWorkspace()
  const nowMs = useTicker((now) => now)
  const projects = useProjects().data ?? EMPTY
  const allChats = useChatSessions().data ?? EMPTY
  const remotes = useRemoteSessions().data ?? EMPTY
  const daemonTerminals = useDaemonTerminals().data ?? EMPTY
  const providerSessions = useProviderSessions()
  const metas = useMemo(() => loadMetas(), [])

  useEffect(() => {
    void syncUiPrefs()
  }, [])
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

  const openItem = (id: string) => {
    openSessionInWorkspace(id)
    if (id.startsWith('term:')) {
      if (pathname !== '/sessions') void navigate({ to: '/sessions' })
    } else void navigate({ to: '/sessions/$id', params: { id } })
  }

  const projectNames = useMemo(() => new Map(projects.map((p) => [p.id, p.name])), [projects])
  const q = filter.trim().toLowerCase()

  const { allItems, activeItems, todayItems, yesterdayItems, olderItems: statusOlder, pastExternal } = useMemo(() => {
    const unified = buildSessionList(
      allChats.filter((chat) => !chat.archived),
      remotes,
      projectNames,
    )
    const nameOf = (item: SessionItem) =>
      item.kind === 'chat' ? metas[item.id]?.title || item.chat.title || item.chat.prompt || item.id : item.remote.name
    const providerOf = (item: SessionItem) => (item.kind === 'chat' ? item.chat.provider ?? '' : 'remote')
    const matchesFilter = (item: SessionItem) =>
      !q || nameOf(item).toLowerCase().includes(q) || providerOf(item).toLowerCase().includes(q) || item.projectName.toLowerCase().includes(q)

    const d = new Date(nowMs)
    const todayStart = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
    const yesterdayStart = todayStart - 86_400_000

    const active: SessionItem[] = []
    const today: SessionItem[] = []
    const yesterday: SessionItem[] = []
    const older: SessionItem[] = []

    const all: SessionItem[] = []

    for (const item of unified) {
      if (!matchesFilter(item)) continue
      all.push(item)
      if (item.bucket === 'input' || item.bucket === 'active') {
        active.push(item)
      } else {
        const b = dayBucket(item.at, todayStart, yesterdayStart)
        if (b === 'today') today.push(item)
        else if (b === 'yesterday') yesterday.push(item)
        else older.push(item)
      }
    }

    const external = (providerSessions.data ?? [])
      .filter((p) => !q || [p.firstPrompt, p.provider, p.cwd].some((v) => v.toLowerCase().includes(q)))
      .sort((a, b) => b.modified.localeCompare(a.modified))
      .slice(0, PAST_LIMIT)

    return { allItems: all, activeItems: active, todayItems: today, yesterdayItems: yesterday, olderItems: older, pastExternal: external }
  }, [allChats, remotes, projectNames, metas, q, nowMs, providerSessions.data])

  const filteredTerminals = useMemo(() => {
    if (!IS_DESK) return []
    return daemonTerminals.filter((t) => !q || t.title.toLowerCase().includes(q) || (t.provider ?? '').toLowerCase().includes(q))
  }, [daemonTerminals, q])

  const olderItems = byProject ? EMPTY : statusOlder
  const projectGroups = useMemo(() => {
    const groups = new Map<string, { id: string; name: string; items: SessionItem[] }>()
    for (const item of allItems) {
      const group = groups.get(item.projectId) ?? { id: item.projectId, name: item.projectName || 'Sans projet', items: [] }
      group.items.push(item)
      groups.set(item.projectId, group)
    }
    return orderProjects([...groups.keys()], prefs.projectOrder).map((id) => groups.get(id)!)
  }, [allItems, prefs.projectOrder])
  const projectIds = projectGroups.map((group) => group.id)

  const totalSessions = (byProject ? allItems.length : activeItems.length + todayItems.length + yesterdayItems.length) + filteredTerminals.length + olderItems.length + pastExternal.length
  const showOlder = olderOpen || q.length > 0

  const toggle = () => {
    setManualCollapsed((value) => {
      writeCollapsed(!value)
      return !value
    })
  }

  const renderSessionRow = (item: SessionItem) => {
    const title = item.kind === 'chat' ? metas[item.id]?.title || item.chat.title || item.chat.prompt || item.id : item.remote.name
    const status = item.kind === 'chat' ? item.chat.status : item.remote.status
    const provider = item.kind === 'chat' ? item.chat.provider ?? '' : 'remote'
    const isCurrent = pathname === `/sessions/${item.id}` || (pathname === '/sessions' && ws.activeId === item.id)
    const look = prefs.sessionAppearance[item.id]
    const tint = look?.color ? SESSION_COLORS[look.color] : undefined
    const glyph = look?.icon && SESSION_ICONS.includes(look.icon as IconName) ? <Icon name={look.icon as IconName} size={12} style={tint ? { color: tint } : undefined} className={tint ? '' : 'text-ink-muted'} /> : <SessionGlyph status={status} />
    if (collapsed) {
      return (
        <div
          key={item.id}
          className="relative"
          onContextMenu={(event) => {
            event.preventDefault()
            if (item.kind === 'chat') setMenuFor(item.id)
          }}
        >
          <button
            type="button"
            title={title}
            aria-label={title}
            aria-current={isCurrent ? 'true' : undefined}
            onClick={() => openItem(item.id)}
            className={`flex h-[30px] w-10 items-center justify-center rounded-sm hover:bg-card pointer-coarse:w-11 pointer-coarse:min-h-11 ${isCurrent ? 'bg-raised' : ''}`}
            style={tint ? { boxShadow: `inset 2px 0 0 ${tint}` } : undefined}
          >
            {glyph}
          </button>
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
          {appearanceFor === item.id ? <AppearancePopover sessionId={item.id} onClose={() => setAppearanceFor(null)} /> : null}
        </div>
      )
    }
    return (
      <div key={item.id} className="group/row relative" onContextMenu={(event) => {
        event.preventDefault()
        if (item.kind === 'chat') setMenuFor(item.id)
      }}>
        <button
          type="button"
          title={title}
          aria-current={isCurrent ? 'true' : undefined}
          onClick={() => openItem(item.id)}
          className={`grid min-h-[42px] w-full grid-cols-[14px_minmax(0,1fr)] items-start gap-x-2 rounded-sm px-2 py-1.5 text-left hover:bg-card ${isCurrent ? 'bg-raised font-semibold' : ''}`}
          style={tint ? { boxShadow: `inset 2px 0 0 ${tint}` } : undefined}
        >
          <span className="mt-1 flex items-center justify-center">{glyph}</span>
          <span className="min-w-0">
            <span className="block truncate text-[13.5px] leading-snug text-ink">{title}</span>
            <span className="flex items-center gap-2 font-mono text-[10.5px] leading-tight text-ink-faint">
              {provider ? <span className="truncate">{providerName(provider)}</span> : null}
              <span className="ml-auto shrink-0">{shortAge(item.at, nowMs)}</span>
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
            onAppearance={() => setAppearanceFor(item.id)}
            onArchive={() => sessionAction.mutate({ id: item.id, action: 'archive' })}
            onDelete={() => {
              if (window.confirm(`Supprimer « ${title} » définitivement ?`)) sessionAction.mutate({ id: item.id, action: 'delete' })
            }}
          />
        ) : null}
        {appearanceFor === item.id ? <AppearancePopover sessionId={item.id} onClose={() => setAppearanceFor(null)} /> : null}
      </div>
    )
  }

  return (
    <nav
      className={`sb-binding relative flex shrink-0 flex-col border-r border-line bg-panel ${collapsed ? 'w-14 items-center px-1.5 py-2.5' : 'w-[264px] py-2.5 pr-2 pl-2.5'}`}
      aria-label="Navigation"
      data-collapsed={collapsed}
    >
      <div className={`flex h-7 items-center gap-2 ${collapsed ? 'justify-center' : 'px-1.5'}`}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true" className="shrink-0">
          <path fill="var(--color-accent)" d="M3 1h10v14H3z" />
          <path fill="var(--color-on-accent)" d="M5 4h6v1H5zM5 7h6v1H5zM5 10h4v1H5z" />
        </svg>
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
          aria-label="Nouvelle discussion"
          title="Nouvelle discussion"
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
              <span className="font-pixel text-xs font-medium text-ink-faint">{totalSessions}</span>
              <span className="flex-1" />
              <div role="group" aria-label="Groupement des sessions" className="inline-flex rounded-sm border border-line p-px text-[11px] font-medium">
                {(['status', 'project'] as const).map((mode) => (
                  <button
                    key={mode}
                    type="button"
                    aria-pressed={prefs.sessionGroupMode === mode}
                    onClick={() => setSessionGroupMode(mode)}
                    className={`rounded-xs px-1.5 py-0.5 ${prefs.sessionGroupMode === mode ? 'bg-raised text-ink' : 'text-ink-faint hover:text-ink'}`}
                  >
                    {mode === 'status' ? 'Par statut' : 'Par projet'}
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
          {byProject ? (
            projectGroups.map((group, index) => (
              <div key={group.id || 'none'} onDragOver={(event) => dragProject !== null && event.preventDefault()} onDrop={() => { if (dragProject !== null && dragProject !== group.id) setProjectOrder(moveProject(projectIds, dragProject, group.id)); setDragProject(null) }}>
                {collapsed ? null : (
                  <div
                    draggable
                    onDragStart={() => setDragProject(group.id)}
                    onDragEnd={() => setDragProject(null)}
                    className={`group/project mt-1 flex h-6 cursor-grab items-center gap-1.5 px-1.5 font-serif text-[13.5px] font-medium italic text-ink-faint ${dragProject === group.id ? 'opacity-50' : ''}`}
                  >
                    <span className="truncate">{group.name}</span>
                    <span className="font-pixel text-[11px] not-italic">{group.items.length}</span>
                    <span className="ml-auto flex opacity-0 group-hover/project:opacity-100 focus-within:opacity-100">
                      <button type="button" aria-label={`Monter le projet ${group.name}`} disabled={index === 0} onClick={() => setProjectOrder(shiftProject(projectIds, group.id, -1))} className="grid size-5 place-items-center rounded-sm not-italic hover:bg-raised hover:text-ink disabled:opacity-30">
                        <Icon name="arrowUp" size={11} />
                      </button>
                      <button type="button" aria-label={`Descendre le projet ${group.name}`} disabled={index === projectGroups.length - 1} onClick={() => setProjectOrder(shiftProject(projectIds, group.id, 1))} className="grid size-5 place-items-center rounded-sm not-italic hover:bg-raised hover:text-ink disabled:opacity-30">
                        <Icon name="arrowUp" size={11} className="rotate-180" />
                      </button>
                    </span>
                  </div>
                )}
                {group.items.map(renderSessionRow)}
              </div>
            ))
          ) : null}
          {!byProject && activeItems.length > 0 ? (
            <>
              {collapsed ? null : (
                <div className="mt-1 flex h-6 items-center gap-1.5 px-1.5 font-serif text-[13.5px] font-medium italic text-ink-faint">
                  <span>En cours</span>
                  <span className="font-pixel text-[11px] not-italic">{activeItems.length}</span>
                </div>
              )}
              {activeItems.map(renderSessionRow)}
            </>
          ) : null}

          {IS_DESK && filteredTerminals.length > 0 ? (
            <>
              {collapsed ? null : (
                <div className="mt-1 flex h-6 items-center gap-1.5 px-1.5 font-serif text-[13.5px] font-medium italic text-ink-faint">
                  <span>Terminaux</span>
                  <span className="font-pixel text-[11px] not-italic">{filteredTerminals.length}</span>
                </div>
              )}
              {filteredTerminals.map((term) => {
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
                        <span className="ml-auto shrink-0">{term.startedAt ? shortAge(Date.parse(term.startedAt), nowMs) : ''}</span>
                      </span>
                    </span>
                  </button>
                )
              })}
            </>
          ) : null}

          {!byProject && todayItems.length > 0 ? (
            <>
              {collapsed ? null : (
                <div className="mt-1 flex h-6 items-center gap-1.5 px-1.5 font-serif text-[13.5px] font-medium italic text-ink-faint">
                  <span>Aujourd&apos;hui</span>
                  <span className="font-pixel text-[11px] not-italic">{todayItems.length}</span>
                </div>
              )}
              {todayItems.map(renderSessionRow)}
            </>
          ) : null}

          {!byProject && yesterdayItems.length > 0 ? (
            <>
              {collapsed ? null : (
                <div className="mt-1 flex h-6 items-center gap-1.5 px-1.5 font-serif text-[13.5px] font-medium italic text-ink-faint">
                  <span>Hier</span>
                  <span className="font-pixel text-[11px] not-italic">{yesterdayItems.length}</span>
                </div>
              )}
              {yesterdayItems.map(renderSessionRow)}
            </>
          ) : null}

          {olderItems.length + pastExternal.length > 0 && !collapsed ? (
            <>
              <button
                type="button"
                aria-expanded={showOlder}
                onClick={() => setOlderOpen((v) => !v)}
                className="mt-1 flex h-6 w-full items-center gap-1.5 px-1.5 font-serif text-[13.5px] font-medium italic text-ink-faint hover:text-ink"
              >
                <span>Plus ancien</span>
                <span className="font-pixel text-[11px] not-italic">{olderItems.length + pastExternal.length}</span>
                <Icon name={showOlder ? 'chevronDown' : 'chevronRight'} size={12} className="ml-auto" />
              </button>
              {showOlder ? (
                <>
                  {resume.isError ? (
                    <p className="px-2 py-1 text-xs text-err" role="alert">
                      Reprise impossible : {resume.error.message}
                    </p>
                  ) : null}
                  {olderItems.map(renderSessionRow)}
                  {pastExternal.map((p) => {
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
                            <span className="truncate">{providerName(p.provider)}</span>
                            <span className="ml-auto shrink-0">{shortAge(Date.parse(p.modified), nowMs)}</span>
                          </span>
                        </span>
                      </button>
                    )
                  })}
                </>
              ) : null}
            </>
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

      {creating ? (
        <Suspense fallback={null}>
          <NewConversationDialog onClose={() => setCreating(false)} />
        </Suspense>
      ) : null}
    </nav>
  )
}
