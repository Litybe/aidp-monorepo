/** Desk window tabs: pure state transitions (no React, no Tauri). The active tab follows the router. */
export interface DeskTab {
  id: string
  /** Route with its search, e.g. `/sessions/abc?x=1`. */
  path: string
  title: string
}

export interface TabsState {
  tabs: DeskTab[]
  activeId: string
}

/** Event name of a tab moved into this window by another Desk window (Tauri `transfer_tab`). */
export const TAB_ATTACH_EVENT = 'aidp://tab-attach'
/** Event name of a tab dragged from another Desk window hovering this one (`{ active, title }`). */
export const TAB_DRAG_HOVER_EVENT = 'aidp://tab-drag-hover'
/** DOM event any component fires to open a route in a new tab (`requestOpenTab`). */
export const OPEN_TAB_EVENT = 'aidp:open-tab'
/** A tab dragged farther than this (px) from the bar leaves the window. */
export const DETACH_DISTANCE = 40

let counter = 0
const nextId = (): string => `tab-${(counter += 1)}`

export const initialTabs = (path: string, title: string): TabsState => {
  const id = nextId()
  return { tabs: [{ id, path, title }], activeId: id }
}

/** Appends a tab and makes it the active one. */
export function openTab(state: TabsState, path: string, title: string): TabsState {
  const id = nextId()
  return { tabs: [...state.tabs, { id, path, title }], activeId: id }
}

/** A tab received from another window: same as opening one. */
export const attachTab = openTab

export const activateTab = (state: TabsState, id: string): TabsState => (state.tabs.some((tab) => tab.id === id) ? { ...state, activeId: id } : state)

/** Removes a tab; the neighbour on its left (else right) takes over when it was the active one. No tab left: `tabs` is empty. */
export function closeTab(state: TabsState, id: string): TabsState {
  const at = state.tabs.findIndex((tab) => tab.id === id)
  if (at < 0) return state
  const tabs = state.tabs.filter((tab) => tab.id !== id)
  if (state.activeId !== id) return { ...state, tabs }
  return { tabs, activeId: tabs[Math.max(0, at - 1)]?.id ?? '' }
}

export const closeOthers = (state: TabsState, id: string): TabsState => {
  const keep = state.tabs.filter((tab) => tab.id === id)
  return keep.length ? { tabs: keep, activeId: id } : state
}

/** Takes the tab out of this window; a window keeps at least one tab, so the only tab stays (`tab` is null). */
export function detachTab(state: TabsState, id: string): { state: TabsState; tab: DeskTab | null } {
  const tab = state.tabs.find((candidate) => candidate.id === id)
  if (!tab || state.tabs.length < 2) return { state, tab: null }
  return { state: closeTab(state, id), tab }
}

/** Puts tab `id` just before tab `beforeId` (end of the bar when null). */
export function moveTab(state: TabsState, id: string, beforeId: string | null): TabsState {
  const tab = state.tabs.find((candidate) => candidate.id === id)
  if (!tab || id === beforeId) return state
  const rest = state.tabs.filter((candidate) => candidate.id !== id)
  const at = beforeId === null ? rest.length : rest.findIndex((candidate) => candidate.id === beforeId)
  if (at < 0) return state
  return { ...state, tabs: [...rest.slice(0, at), tab, ...rest.slice(at)] }
}

/** The active tab shows the route the router is on. */
export function followRoute(state: TabsState, path: string, title: string): TabsState {
  const active = state.tabs.find((tab) => tab.id === state.activeId)
  if (!active || (active.path === path && active.title === title)) return state
  return { ...state, tabs: state.tabs.map((tab) => (tab.id === active.id ? { ...tab, path, title } : tab)) }
}

/** Tab strip rectangle, in client pixels. */
export interface Box {
  top: number
  bottom: number
}

/**
 * What a drag end means. `leave`: the pointer ended far enough above or below the bar, or outside the window.
 * `probe`: WebView2 reports a `none` drop effect at 0,0 for a drag ending outside the window (Escape looks the same), so the
 * page's coordinates say nothing: the shell checks the real cursor. Otherwise `stay`.
 */
export function dragEndAction(end: { x: number; y: number; dropEffect: string }, bar: Box, viewport: { width: number; height: number }): 'stay' | 'leave' | 'probe' {
  if (end.dropEffect === 'none' && end.x === 0 && end.y === 0) return 'probe'
  const outside = end.x < 0 || end.y < 0 || end.x > viewport.width || end.y > viewport.height
  return outside || end.y > bar.bottom + DETACH_DISTANCE || end.y < bar.top - DETACH_DISTANCE ? 'leave' : 'stay'
}

/** Tab before which a dragged tab lands when the pointer is at `x` over tab `id` (left half: that tab; right half: the next one, null at the end). */
export function dropBefore(tabs: DeskTab[], id: string, x: number, left: number, width: number): string | null {
  if (x < left + width / 2) return id
  return tabs[tabs.findIndex((tab) => tab.id === id) + 1]?.id ?? null
}

/** Only `/path?query` routes are accepted from outside (events): same rule as the Tauri side. */
export const isSafeRoute = (route: unknown): route is string =>
  typeof route === 'string' && route.startsWith('/') && !route.includes('//') && !/[:\\\s]/.test(route)

/** Asks the title bar to open `path` in a new tab (Desk only: nothing listens elsewhere). */
export const requestOpenTab = (path: string): void => {
  window.dispatchEvent(new CustomEvent<string>(OPEN_TAB_EVENT, { detail: path }))
}
