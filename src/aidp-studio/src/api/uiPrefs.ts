import { useSyncExternalStore } from 'react'

export type SessionGroupMode = 'status' | 'project'

export interface SessionAppearance {
  color?: string | undefined
  icon?: string | undefined
}

/** UI preferences kept per user: sidebar layout, session look, favourite models. */
export interface UiPrefs {
  /** Project ids, top to bottom (« Par projet » grouping). Unknown projects go last. */
  projectOrder: string[]
  sessionGroupMode: SessionGroupMode
  sessionAppearance: Record<string, SessionAppearance>
  /** Model ids pinned to the top of their provider group. */
  favoriteModels: string[]
}

/** Where the prefs live. `localStorage` today; swap it with `setUiPrefsStorage` for a daemon-backed one. */
export interface UiPrefsStorage {
  load(): Partial<UiPrefs>
  save(prefs: UiPrefs): void
}

const KEY = 'aidp-studio.uiPrefs'

export const localUiPrefsStorage: UiPrefsStorage = {
  load() {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<UiPrefs>
    } catch {
      return {}
    }
  },
  save(prefs) {
    try {
      localStorage.setItem(KEY, JSON.stringify(prefs))
    } catch {
      // Storage disabled: the choice lasts for this page only.
    }
  },
}

const DEFAULTS: UiPrefs = { projectOrder: [], sessionGroupMode: 'status', sessionAppearance: {}, favoriteModels: [] }

let storage: UiPrefsStorage = localUiPrefsStorage
let current: UiPrefs | null = null
const listeners = new Set<() => void>()

function normalize(raw: Partial<UiPrefs>): UiPrefs {
  const strings = (value: unknown): string[] => (Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : [])
  return {
    projectOrder: strings(raw.projectOrder),
    sessionGroupMode: raw.sessionGroupMode === 'project' ? 'project' : 'status',
    sessionAppearance: raw.sessionAppearance && typeof raw.sessionAppearance === 'object' ? raw.sessionAppearance : {},
    favoriteModels: strings(raw.favoriteModels),
  }
}

export function getUiPrefs(): UiPrefs {
  current ??= normalize(storage.load())
  return current
}

function update(patch: Partial<UiPrefs>): void {
  current = { ...getUiPrefs(), ...patch }
  storage.save(current)
  listeners.forEach((listener) => listener())
}

export function subscribeUiPrefs(listener: () => void): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

/** Replaces the backing store and reloads from it. */
export function setUiPrefsStorage(next: UiPrefsStorage): void {
  storage = next
  current = null
  listeners.forEach((listener) => listener())
}

/** Drops the in-memory copy (tests). */
export function resetUiPrefs(): void {
  current = null
  listeners.forEach((listener) => listener())
}

export const useUiPrefs = (): UiPrefs => useSyncExternalStore(subscribeUiPrefs, getUiPrefs, () => DEFAULTS)

export const setSessionGroupMode = (mode: SessionGroupMode): void => update({ sessionGroupMode: mode })

export function toggleFavoriteModel(id: string): void {
  const favorites = getUiPrefs().favoriteModels
  update({ favoriteModels: favorites.includes(id) ? favorites.filter((item) => item !== id) : [...favorites, id] })
}

export function setSessionAppearance(sessionId: string, appearance: SessionAppearance): void {
  const { [sessionId]: _old, ...rest } = getUiPrefs().sessionAppearance
  const clean = Object.fromEntries(Object.entries(appearance).filter(([, value]) => value)) as SessionAppearance
  update({ sessionAppearance: Object.keys(clean).length ? { ...rest, [sessionId]: clean } : rest })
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
