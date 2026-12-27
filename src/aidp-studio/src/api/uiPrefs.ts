import { useSyncExternalStore } from 'react'
import { createListeners, readStoredJson, writeStored } from '../lib/storage'
import { apiGet, apiSend } from './http'

export type SessionGroupMode = 'date' | 'status' | 'project'
export type SessionKindFilter = 'all' | 'chats' | 'workflows'

export const SIDEBAR_MIN = 200
export const SIDEBAR_MAX = 420
export const SIDEBAR_DEFAULT = 264

/** Sidebar width kept inside [SIDEBAR_MIN, SIDEBAR_MAX]; the default for anything not a number. */
export const clampSidebarWidth = (value: unknown): number =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, Math.round(value))) : SIDEBAR_DEFAULT

export interface SessionAppearance {
  color?: string | undefined
  icon?: string | undefined
}

export const PANEL_MIN = 260
export const PANEL_MAX = 640

/** Session side panel width kept inside [PANEL_MIN, PANEL_MAX]; `null` (the per-tab default) for anything not a number. */
export const clampPanelWidth = (value: unknown): number | null =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(PANEL_MAX, Math.max(PANEL_MIN, Math.round(value))) : null

/** UI preferences kept per user: sidebar layout, session look, favourite models. */
export interface UiPrefs {
  /** Project ids, top to bottom (« Par projet » grouping). Unknown projects go last. */
  projectOrder: string[]
  sessionGroupMode: SessionGroupMode
  /** Which sessions the sidebar and the sessions page list. */
  sessionKind: SessionKindFilter
  /** Providers whose sessions started outside AIDP are listed too; none by default. */
  externalSources: string[]
  sessionAppearance: Record<string, SessionAppearance>
  /** Colour and icon per project id (header of the « Par projet » groups). */
  projectAppearance: Record<string, SessionAppearance>
  /** Model ids pinned to the top of their provider group. */
  favoriteModels: string[]
  /** Left sidebar width in px (local to the device). */
  sidebarWidth: number
  /** Right session panel width in px; `null` = the default of the open tab. */
  sessionPanelWidth: number | null
  /** Explicit fold state per sidebar section key (`true` = folded); absent = the section's default. */
  collapsedSections: Record<string, boolean>
  /** Chat: tool diffs folded behind « Afficher » (local to the device). */
  hideCodeDiffs: boolean
  /** Chat: successful read-only tool calls hidden. */
  hideToolProgress: boolean
  /** Chat: old/new line numbers in tool diffs. */
  showDiffLineNumbers: boolean
}

/** The prefs the daemon keeps (`GET`/`PATCH /api/ui-prefs`); `localStorage` is the optimistic cache. */
const SYNCED_KEYS = ['projectOrder', 'sessionGroupMode', 'sessionKind', 'externalSources', 'favoriteModels', 'projectAppearance', 'sessionPanelWidth'] as const

/** Where the local copy lives; swap it with `setUiPrefsStorage` (tests). */
export interface UiPrefsStorage {
  load(): Partial<UiPrefs>
  save(prefs: UiPrefs): void
}

const KEY = 'aidp-studio.uiPrefs'

export const localUiPrefsStorage: UiPrefsStorage = {
  load: () => (readStoredJson(KEY) ?? {}) as Partial<UiPrefs>,
  save: (prefs) => writeStored(KEY, JSON.stringify(prefs)),
}

const DEFAULTS: UiPrefs = { projectOrder: [], sessionGroupMode: 'date', sessionKind: 'all', externalSources: [], sessionAppearance: {}, projectAppearance: {}, favoriteModels: [], sidebarWidth: SIDEBAR_DEFAULT, sessionPanelWidth: null, collapsedSections: {}, hideCodeDiffs: false, hideToolProgress: false, showDiffLineNumbers: false }

let storage: UiPrefsStorage = localUiPrefsStorage
let current: UiPrefs | null = null
const { subscribe, emit } = createListeners()

function normalize(raw: Partial<UiPrefs>): UiPrefs {
  const strings = (value: unknown): string[] => (Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : [])
  return {
    projectOrder: strings(raw.projectOrder),
    sessionGroupMode: raw.sessionGroupMode === 'project' || raw.sessionGroupMode === 'status' ? raw.sessionGroupMode : 'date',
    sessionKind: raw.sessionKind === 'chats' || raw.sessionKind === 'workflows' ? raw.sessionKind : 'all',
    externalSources: strings(raw.externalSources),
    sessionAppearance: raw.sessionAppearance && typeof raw.sessionAppearance === 'object' ? raw.sessionAppearance : {},
    favoriteModels: strings(raw.favoriteModels),
    projectAppearance: raw.projectAppearance && typeof raw.projectAppearance === 'object' ? raw.projectAppearance : {},
    sidebarWidth: clampSidebarWidth(raw.sidebarWidth),
    sessionPanelWidth: clampPanelWidth(raw.sessionPanelWidth),
    collapsedSections: raw.collapsedSections && typeof raw.collapsedSections === 'object' ? raw.collapsedSections : {},
    hideCodeDiffs: raw.hideCodeDiffs === true,
    hideToolProgress: raw.hideToolProgress === true,
    showDiffLineNumbers: raw.showDiffLineNumbers === true,
  }
}

export function getUiPrefs(): UiPrefs {
  current ??= normalize(storage.load())
  return current
}

function commit(next: UiPrefs): void {
  current = next
  storage.save(current)
  emit()
}

function update(patch: Partial<UiPrefs>): void {
  commit({ ...getUiPrefs(), ...patch })
  const synced = Object.fromEntries(SYNCED_KEYS.filter((key) => key in patch).map((key) => [key, patch[key]]))
  if (Object.keys(synced).length) void apiSend('PATCH', '/ui-prefs', synced).catch(() => {})
}

/** Loads the daemon's prefs over the local copy; a daemon with none yet receives the local ones. Failures keep the local copy. */
export async function syncUiPrefs(): Promise<void> {
  try {
    const remote = await apiGet<Partial<UiPrefs>>('/ui-prefs')
    const known = SYNCED_KEYS.filter((key) => key in remote)
    if (known.length === 0) {
      const local = getUiPrefs()
      const seed = { projectOrder: local.projectOrder, sessionGroupMode: local.sessionGroupMode, favoriteModels: local.favoriteModels }
      if (local.projectOrder.length || local.favoriteModels.length || local.sessionGroupMode !== 'date') await apiSend('PATCH', '/ui-prefs', seed)
      return
    }
    commit(normalize({ ...getUiPrefs(), ...Object.fromEntries(known.map((key) => [key, remote[key]])) }))
  } catch {
    // Daemon unreachable or older: the local copy stays.
  }
}

/** Takes the colour and icon the daemon holds for sessions over the local ones; never pushes back. */
export function hydrateSessionAppearance(sessions: readonly { id: string; color?: string | null | undefined; icon?: string | null | undefined }[]): void {
  const known = getUiPrefs().sessionAppearance
  let next: Record<string, SessionAppearance> | null = null
  for (const { id, color, icon } of sessions) {
    if (!color && !icon) continue
    const look = { ...(color ? { color } : {}), ...(icon ? { icon } : {}) }
    if (known[id]?.color === look.color && known[id]?.icon === look.icon) continue
    next ??= { ...known }
    next[id] = look
  }
  if (next) commit({ ...getUiPrefs(), sessionAppearance: next })
}

export const subscribeUiPrefs = subscribe

/** Replaces the backing store and reloads from it. */
export function setUiPrefsStorage(next: UiPrefsStorage): void {
  storage = next
  current = null
  emit()
}

/** Drops the in-memory copy (tests). */
export function resetUiPrefs(): void {
  current = null
  emit()
}

export const useUiPrefs = (): UiPrefs => useSyncExternalStore(subscribeUiPrefs, getUiPrefs, () => DEFAULTS)

export const setSessionGroupMode = (mode: SessionGroupMode): void => update({ sessionGroupMode: mode })

export const setSessionKind = (kind: SessionKindFilter): void => update({ sessionKind: kind })

export function setExternalSource(provider: string, shown: boolean): void {
  const others = getUiPrefs().externalSources.filter((id) => id !== provider)
  update({ externalSources: shown ? [...others, provider] : others })
}

export const setHideCodeDiffs = (value: boolean): void => update({ hideCodeDiffs: value })

export const setHideToolProgress = (value: boolean): void => update({ hideToolProgress: value })

export const setShowDiffLineNumbers = (value: boolean): void => update({ showDiffLineNumbers: value })

export const setSidebarWidth = (width: number): void => update({ sidebarWidth: clampSidebarWidth(width) })

export const setSessionPanelWidth = (width: number): void => update({ sessionPanelWidth: clampPanelWidth(width) })

export function setProjectAppearance(projectId: string, patch: SessionAppearance): void {
  const rest = Object.fromEntries(Object.entries(getUiPrefs().projectAppearance).filter(([key]) => key !== projectId))
  const clean = Object.fromEntries(Object.entries(patch).filter(([, value]) => value)) as SessionAppearance
  update({ projectAppearance: Object.keys(clean).length ? { ...rest, [projectId]: clean } : rest })
}

export const setSectionFolded = (key: string, folded: boolean): void => update({ collapsedSections: { ...getUiPrefs().collapsedSections, [key]: folded } })

export function toggleFavoriteModel(id: string): void {
  const favorites = getUiPrefs().favoriteModels
  update({ favoriteModels: favorites.includes(id) ? favorites.filter((item) => item !== id) : [...favorites, id] })
}

export function setSessionAppearance(sessionId: string, appearance: SessionAppearance): void {
  const rest = Object.fromEntries(Object.entries(getUiPrefs().sessionAppearance).filter(([key]) => key !== sessionId))
  const clean = Object.fromEntries(Object.entries(appearance).filter(([, value]) => value)) as SessionAppearance
  commit({ ...getUiPrefs(), sessionAppearance: Object.keys(clean).length ? { ...rest, [sessionId]: clean } : rest })
  void apiSend('PATCH', `/sessions/${encodeURIComponent(sessionId)}`, { color: clean.color ?? null, icon: clean.icon ?? null }).catch(() => {})
}

/** Gives every listed session the project colour (`undefined` clears it); the icon of each stays. */
export function applyColorToSessions(sessionIds: readonly string[], color: string | undefined): void {
  for (const id of sessionIds) {
    const { icon } = getUiPrefs().sessionAppearance[id] ?? {}
    setSessionAppearance(id, { color, icon })
  }
}

export const setProjectOrder = (order: string[]): void => update({ projectOrder: order })

/** `ids` sorted by `order`; ids missing from `order` keep their relative position, after the known ones. */
export function orderProjects(ids: readonly string[], order: readonly string[]): string[] {
  const rank = (id: string) => {
    const at = order.indexOf(id)
    return at < 0 ? order.length : at
  }
  return [...ids].sort((a, b) => rank(a) - rank(b))
}

/** `ids` with `from` moved to the position of `to`. */
export function moveProject(ids: readonly string[], from: string, to: string): string[] {
  const list = ids.filter((id) => id !== from)
  const at = list.indexOf(to)
  if (at < 0 || !ids.includes(from)) return [...ids]
  const target = ids.indexOf(from) < ids.indexOf(to) ? at + 1 : at
  list.splice(target, 0, from)
  return list
}

/** `ids` with `id` moved one step up (-1) or down (+1). */
export function shiftProject(ids: readonly string[], id: string, step: -1 | 1): string[] {
  const at = ids.indexOf(id)
  const to = at + step
  if (at < 0 || to < 0 || to >= ids.length) return [...ids]
  const list = [...ids]
  ;[list[at], list[to]] = [list[to]!, list[at]!]
  return list
}

/** Favourites first, each side keeping its order. */
export function favoritesFirst<T extends { id: string }>(choices: readonly T[], favorites: readonly string[]): T[] {
  return [...choices.filter((choice) => favorites.includes(choice.id)), ...choices.filter((choice) => !favorites.includes(choice.id))]
}
