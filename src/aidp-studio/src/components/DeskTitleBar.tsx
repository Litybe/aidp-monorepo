import { useRouter, useRouterState } from '@tanstack/react-router'
import { useCallback, useEffect, useRef, useState, type DragEvent, type MouseEvent, type ReactNode } from 'react'
import { IS_DESK } from '../api/base'
import { useAllSessions } from '../api/f1queries'
import type { SessionInfo } from '../api/types'
import { sessionTitle } from '../pages/sessions/sessionList'
import { deskWindow, dropTabAtCursor, listDeskWindows, onTabAttach, onTabDragHover, openInNewWindow, tabDragEnd, tabDragStart, transferTab, type DeskWindowInfo } from '../desk/native'
import {
  activateTab,
  attachTab,
  closeOthers,
  closeTab,
  detachTab,
  dragEndAction,
  dropBefore,
  followRoute,
  initialTabs,
  isSafeRoute,
  moveTab,
  OPEN_TAB_EVENT,
  type DeskTab,
  type TabsState,
} from '../desk/tabs'
import { pageTitle } from './nav'

const BUTTON = 'grid h-full w-11 place-items-center text-ink-muted transition-colors hover:bg-raised hover:text-ink'
const MENU_ITEM = 'block w-full truncate px-3 py-1.5 text-left text-xs text-ink hover:bg-raised disabled:cursor-default disabled:text-ink-faint disabled:hover:bg-transparent'

interface TabMenu {
  id: string
  x: number
  y: number
  windows: DeskWindowInfo[]
}

/** Title of the tab for a route: the page name, or the session's own title on `/sessions/:id`. */
function tabTitle(pathname: string, sessions: readonly SessionInfo[]): string {
  const id = pathname.startsWith('/sessions/') ? pathname.slice('/sessions/'.length) : ''
  const session = id ? sessions.find((candidate) => candidate.id === id) : undefined
  return session?.title || session?.prompt ? sessionTitle(session).slice(0, session.title ? undefined : 40) : pageTitle(pathname)
}

/** Browser-like tabs of the Desk window: each one is a route; drag to reorder, drag out or right-click to detach or move to another window. */
function DeskTabs() {
  const router = useRouter()
  const pathname = useRouterState({ select: (state) => state.location.pathname })
  const search = useRouterState({ select: (state) => state.location.searchStr })
  const sessions = useAllSessions()
  const path = pathname + search
  const title = tabTitle(pathname, sessions)
  const [state, setState] = useState<TabsState>(() => initialTabs(path, title))
  const [menu, setMenu] = useState<TabMenu | null>(null)
  const [dragId, setDragId] = useState<string | null>(null)
  /** Where a dragged tab would land in this bar: before this tab (null: at the end). */
  const [slot, setSlot] = useState<{ before: string | null } | null>(null)
  /** Title of a tab another window is dragging over this one. */
  const [ghost, setGhost] = useState<string | null>(null)
  const barRef = useRef<HTMLDivElement>(null)

  // The active tab shows the route the router is on (state derived from props, adjusted during render).
  const followed = followRoute(state, path, title)
  if (followed !== state) setState(followed)

  const go = useCallback((route: string) => router.history.push(route), [router])
  const openRoute = useCallback(
    (route: string, tabName: string) => {
      setState((current) => attachTab(current, route, tabName))
      go(route)
    },
    [go],
  )

  useEffect(() => {
    const onOpen = (event: Event) => {
      const route = (event as CustomEvent<unknown>).detail
      if (isSafeRoute(route)) openRoute(route, pageTitle(route.split('?')[0] ?? route))
    }
    window.addEventListener(OPEN_TAB_EVENT, onOpen)
    return () => window.removeEventListener(OPEN_TAB_EVENT, onOpen)
  }, [openRoute])

  /** Ctrl+click or middle click on an in-app link opens it in a new tab instead of navigating. */
  useEffect(() => {
    const onLink = (event: globalThis.MouseEvent) => {
      const wanted = event.type === 'auxclick' ? event.button === 1 : event.button === 0 && (event.ctrlKey || event.metaKey)
      const link = wanted ? (event.target as Element | null)?.closest?.('a[href]') : null
      const href = link?.getAttribute('href')
      if (!href || !isSafeRoute(href)) return
      event.preventDefault()
      openRoute(href, pageTitle(href.split('?')[0] ?? href))
    }
    document.addEventListener('click', onLink, true)
    document.addEventListener('auxclick', onLink, true)
    return () => {
      document.removeEventListener('click', onLink, true)
      document.removeEventListener('auxclick', onLink, true)
    }
  }, [openRoute])

  useEffect(() => {
    let off: (() => void) | undefined
    let gone = false
    void onTabAttach((tab) => {
      setGhost(null)
      if (isSafeRoute(tab.path)) openRoute(tab.path, String(tab.title ?? '').slice(0, 120) || pageTitle(tab.path.split('?')[0] ?? tab.path))
    }).then((fn) => (gone ? fn() : (off = fn)), () => undefined)
    return () => {
      gone = true
      off?.()
    }
  }, [openRoute])

  useEffect(() => {
    let off: (() => void) | undefined
    let gone = false
    void onTabDragHover((hover) => setGhost(hover.active ? hover.title || 'Onglet' : null)).then((fn) => (gone ? fn() : (off = fn)), () => undefined)
    return () => {
      gone = true
      off?.()
    }
  }, [])

  useEffect(() => {
    if (!menu) return
    const close = () => setMenu(null)
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && close()
    window.addEventListener('click', close)
    window.addEventListener('blur', close)
    window.addEventListener('keydown', onKey)
    return () => {
      window.removeEventListener('click', close)
      window.removeEventListener('blur', close)
      window.removeEventListener('keydown', onKey)
    }
  }, [menu])

  /** Applies a new tab list; follows the route of the tab that became active (an emptied window keeps one `/` tab). */
  const commit = (next: TabsState) => {
    if (next.tabs.length === 0) {
      setState(initialTabs('/', pageTitle('/')))
      go('/')
      return
    }
    setState(next)
    const active = next.tabs.find((tab) => tab.id === next.activeId)
    if (active && next.activeId !== state.activeId) go(active.path)
  }

  const select = (id: string) => {
    setMenu(null)
    if (id !== state.activeId) commit(activateTab(state, id))
  }
  const close = (id: string) => commit(closeTab(state, id))

  /** Takes the tab out of this window once it lives elsewhere. */
  const release = (id: string, move: (tab: DeskTab) => Promise<unknown>) => {
    const tab = state.tabs.find((candidate) => candidate.id === id)
    if (!tab) return
    const solo = state.tabs.length < 2
    void move(tab).then(
      () => (solo ? void deskWindow()?.close() : commit(detachTab(state, id).state)),
      () => undefined,
    )
  }
  const detach = (id: string) => state.tabs.length > 1 && release(id, (tab) => openInNewWindow(tab.path))
  const moveToWindow = (id: string, label: string) => release(id, (tab) => transferTab(label, tab.path, tab.title))

  const openMenu = (event: MouseEvent, id: string) => {
    event.preventDefault()
    setMenu({ id, x: event.clientX, y: event.clientY, windows: [] })
    void listDeskWindows().then(
      (windows) => setMenu((current) => (current && current.id === id ? { ...current, windows } : current)),
      () => undefined,
    )
  }

  const onDragEnd = (event: DragEvent, id: string) => {
    setDragId(null)
    setSlot(null)
    void tabDragEnd().catch(() => undefined)
    const rect = barRef.current?.getBoundingClientRect()
    if (!rect) return
    const end = { x: event.clientX, y: event.clientY, dropEffect: event.dataTransfer.dropEffect }
    const action = dragEndAction(end, rect, { width: window.innerWidth, height: window.innerHeight })
    // The shell checks the real cursor: onto another Desk window, or out of this one; '-' means the tab stays.
    if (action !== 'stay') {
      release(id, async (tab) => {
        const target = await dropTabAtCursor(tab.path, tab.title, action === 'leave', state.tabs.length < 2)
        if (target === '-') throw new Error('stay')
      })
    }
  }

  const menuTab = menu ? state.tabs.find((tab) => tab.id === menu.id) : undefined
  const sole = state.tabs.length < 2
  return (
    <>
      <div
        ref={barRef}
        data-tauri-drag-region
        data-tab-ui
        role="tablist"
        aria-label="Onglets"
        onDragOver={(event) => {
          if (!dragId) return
          event.preventDefault()
          if (event.target === event.currentTarget) setSlot({ before: null })
        }}
        onDragLeave={(event) => !event.currentTarget.contains(event.relatedTarget as Node | null) && setSlot(null)}
        onDrop={() => {
          if (dragId) setState((current) => moveTab(current, dragId, null))
          setDragId(null)
          setSlot(null)
        }}
        className={`flex h-full min-w-0 items-stretch ${ghost !== null ? 'bg-accent-soft shadow-[inset_0_0_0_2px_var(--color-accent)]' : ''}`}
      >
        {state.tabs.map((tab) => {
          const active = tab.id === state.activeId
          return (
            <div
              key={tab.id}
              role="tab"
              aria-selected={active}
              tabIndex={0}
              draggable
              title={tab.title}
              data-active={active}
              onClick={() => select(tab.id)}
              onKeyDown={(event) => (event.key === 'Enter' || event.key === ' ') && select(tab.id)}
              onMouseDown={(event) => event.button === 1 && event.preventDefault()}
              onAuxClick={(event) => {
                if (event.button === 1) close(tab.id)
              }}
              onContextMenu={(event) => openMenu(event, tab.id)}
              onDragStart={(event) => {
                event.dataTransfer.setData('text/plain', tab.id)
                event.dataTransfer.effectAllowed = 'move'
                setDragId(tab.id)
                void tabDragStart(tab.title).catch(() => undefined)
              }}
              onDragOver={(event) => {
                if (!dragId) return
                event.preventDefault()
                const box = event.currentTarget.getBoundingClientRect()
                const before = dropBefore(state.tabs, tab.id, event.clientX, box.left, box.width)
                setSlot((current) => (current?.before === before ? current : { before }))
              }}
              onDrop={(event) => {
                event.stopPropagation()
                if (dragId) {
                  const box = event.currentTarget.getBoundingClientRect()
                  const before = dropBefore(state.tabs, tab.id, event.clientX, box.left, box.width)
                  setState((current) => moveTab(current, dragId, before))
                }
                setDragId(null)
                setSlot(null)
              }}
              onDragEnd={(event) => onDragEnd(event, tab.id)}
              className={`group/tab relative flex w-36 min-w-20 shrink cursor-default items-center gap-1 border-r border-line pr-1 pl-2.5 text-xs ${active ? 'bg-canvas text-ink shadow-[inset_0_-2px_0_var(--color-accent)]' : 'text-ink-muted hover:bg-raised hover:text-ink'} ${dragId === tab.id ? 'opacity-50' : ''}`}
            >
              {slot && slot.before === tab.id ? <span aria-hidden="true" data-testid="drop-slot" className="pointer-events-none absolute inset-y-0 left-0 w-0.5 bg-accent" /> : null}
              <span className="min-w-0 flex-1 truncate">{tab.title}</span>
              <button
                type="button"
                aria-label={`Fermer l'onglet ${tab.title}`}
                title="Fermer l'onglet"
                onClick={(event) => {
                  event.stopPropagation()
                  close(tab.id)
                }}
                className={`grid size-4 shrink-0 place-items-center rounded-sm hover:bg-line ${active ? '' : 'opacity-0 group-hover/tab:opacity-100'}`}
              >
                <svg aria-hidden="true" width="8" height="8" viewBox="0 0 10 10"><path d="M1 1l8 8M9 1L1 9" stroke="currentColor" strokeWidth="1.2" /></svg>
              </button>
            </div>
          )
        })}
        {slot && slot.before === null ? <span aria-hidden="true" data-testid="drop-slot" className="pointer-events-none my-0 w-0.5 shrink-0 self-stretch bg-accent" /> : null}
        {ghost !== null ? (
          <div role="presentation" data-testid="ghost-tab" className="pointer-events-none flex w-36 min-w-20 shrink items-center bg-accent/25 pr-1 pl-2.5 text-xs font-medium text-ink">
            <span className="min-w-0 flex-1 truncate">{ghost}</span>
          </div>
        ) : null}
        <span data-tauri-drag-region data-testid="tabs-drag-zone" className="min-w-4 flex-1 self-stretch" />
      </div>
      <button type="button" data-tab-ui aria-label="Nouvel onglet" title="Nouvel onglet" onClick={() => openRoute('/', pageTitle('/'))} className="grid h-full w-8 shrink-0 place-items-center text-ink-muted hover:bg-raised hover:text-ink">
        <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10"><path d="M5 0v10M0 5h10" stroke="currentColor" strokeWidth="1.2" /></svg>
      </button>
      {menu && menuTab ? (
        <div role="menu" aria-label="Onglet" data-tab-ui style={{ position: 'fixed', top: Math.min(menu.y, window.innerHeight - 160), left: Math.min(menu.x, window.innerWidth - 230) }} className="z-50 w-56 rounded-card border border-line-strong bg-card py-1 shadow-[var(--shadow-popover)]" onClick={(event) => event.stopPropagation()}>
          <button type="button" role="menuitem" disabled={sole} className={MENU_ITEM} onClick={() => { setMenu(null); detach(menu.id) }}>Détacher dans une fenêtre</button>
          {menu.windows.map((target) => (
            <button key={target.label} type="button" role="menuitem" className={MENU_ITEM} onClick={() => { setMenu(null); moveToWindow(menu.id, target.label) }}>
              Déplacer vers {target.title || target.label}
            </button>
          ))}
          <button type="button" role="menuitem" className={MENU_ITEM} onClick={() => { setMenu(null); close(menu.id) }}>Fermer</button>
          <button type="button" role="menuitem" disabled={sole} className={MENU_ITEM} onClick={() => { setMenu(null); commit(closeOthers(state, menu.id)) }}>Fermer les autres</button>
        </div>
      ) : null}
    </>
  )
}

/** Title bar of the Desk window (native decorations are off): theme colours, tabs, draggable, minimise / maximise / close. */
export function DeskTitleBar() {
  const [maximized, setMaximized] = useState(false)
  useEffect(() => {
    const win = deskWindow()
    if (!win) return
    let off: (() => void) | undefined
    const sync = () => void win.isMaximized().then(setMaximized, () => undefined)
    sync()
    void win.onResized(sync).then((fn) => (off = fn), () => undefined)
    return () => off?.()
  }, [])
  const win = deskWindow()
  return (
    <div data-tauri-drag-region onDoubleClick={(event) => !(event.target as HTMLElement).closest('[data-tab-ui]') && void win?.toggleMaximize()} className="flex h-8 shrink-0 select-none items-center border-b border-line bg-panel pl-2.5" role="toolbar" aria-label="Barre de titre">
      <img src={`${import.meta.env.BASE_URL}favicon.svg`} alt="AIDP Desk" width={14} height={14} className="pointer-events-none mr-2 shrink-0 [image-rendering:pixelated]" />
      <DeskTabs />
      <span data-tauri-drag-region className="min-w-8 flex-1 self-stretch" />
      <button type="button" aria-label="Réduire" title="Réduire" className={BUTTON} onClick={() => void win?.minimize()}>
        <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor" strokeWidth="1" /></svg>
      </button>
      <button type="button" aria-label={maximized ? 'Restaurer' : 'Agrandir'} title={maximized ? 'Restaurer' : 'Agrandir'} className={BUTTON} onClick={() => void win?.toggleMaximize()}>
        {maximized ? (
          <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor"><path d="M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z" /></svg>
        ) : (
          <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor"><path d="M.5.5h9v9h-9z" /></svg>
        )}
      </button>
      <button type="button" aria-label="Fermer" title="Fermer" className={`${BUTTON} hover:!bg-[#e81123] hover:!text-white`} onClick={() => void win?.close()}>
        <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" strokeWidth="1" /></svg>
      </button>
    </div>
  )
}

/** Desk only: stacks the title bar above the app; the app keeps the rest of the height. Elsewhere a pass-through. */
export function DeskFrame({ children }: { children: ReactNode }) {
  if (!IS_DESK) return children
  return (
    <div className="flex h-dvh flex-col">
      <DeskTitleBar />
      <div className="min-h-0 flex-1 [&>*]:h-full!">{children}</div>
    </div>
  )
}
