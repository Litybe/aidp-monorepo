import { useSyncExternalStore } from 'react'
import { isLive } from './sessionState'

export type LocalStatus = 'en_cours' | 'a_reprendre' | 'termine' | 'archive'
export type SessionLayout = '1' | '2' | 'grid'

export interface SessionMeta {
  status?: LocalStatus
  pinned?: boolean
  title?: string
}

export interface WorkspaceState {
  openIds: string[]
  activeId: string | null
  layout: SessionLayout
  sideOpen: boolean
}

const META_KEY = 'aidp-studio-sessions-meta'
const WORKSPACE_KEY = 'aidp-studio-open-sessions'

export const STATUS_OPTIONS: { value: LocalStatus; label: string }[] = [
  { value: 'en_cours', label: 'en cours' },
  { value: 'a_reprendre', label: 'à reprendre' },
  { value: 'termine', label: 'terminé' },
  { value: 'archive', label: 'archivé' },
]

export function loadMetas(): Record<string, SessionMeta> {
  const out: Record<string, SessionMeta> = Object.create(null) as Record<string, SessionMeta>
  try {
    const raw = localStorage.getItem(META_KEY)
    if (!raw) return out
    const parsed: unknown = JSON.parse(raw)
    if (parsed === null || typeof parsed !== 'object' || Array.isArray(parsed)) return out
    for (const [k, v] of Object.entries(parsed)) {
      if (v !== null && typeof v === 'object' && !Array.isArray(v)) out[k] = v as SessionMeta
    }
    return out
  } catch {
    return out
  }
}

export function saveMetas(metas: Record<string, SessionMeta>): void {
  try {
    localStorage.setItem(META_KEY, JSON.stringify(metas))
  } catch {
    // ignore storage quota errors
  }
}

/** Live daemon status wins; else manual override; else mapped daemon status. */
export function effectiveSessionStatus(daemonStatus: string, meta?: SessionMeta): LocalStatus {
  if (isLive(daemonStatus)) return 'en_cours'
  if (meta?.status) return meta.status
  if (daemonStatus === 'done') return 'termine'
  if (daemonStatus === 'failed' || daemonStatus === 'cancelled' || daemonStatus === 'orphaned' || daemonStatus === 'exited') {
    return 'a_reprendre'
  }
  return 'a_reprendre'
}

const DEFAULT_WORKSPACE: WorkspaceState = {
  openIds: [],
  activeId: null,
  layout: '1',
  sideOpen: true,
}

const wsListeners = new Set<() => void>()
let cachedRaw: string | null | undefined
let cachedWs: WorkspaceState = DEFAULT_WORKSPACE

function parseWorkspace(raw: string | null): WorkspaceState {
  if (!raw) return DEFAULT_WORKSPACE
  try {
    const parsed = JSON.parse(raw) as Partial<WorkspaceState>
    const openIds = Array.isArray(parsed.openIds) ? parsed.openIds.filter((id): id is string => typeof id === 'string') : []
    const layout: SessionLayout = parsed.layout === '2' || parsed.layout === 'grid' ? parsed.layout : '1'
    const activeId = typeof parsed.activeId === 'string' && openIds.includes(parsed.activeId) ? parsed.activeId : (openIds[0] ?? null)
    const sideOpen = typeof parsed.sideOpen === 'boolean' ? parsed.sideOpen : true
    return { openIds, activeId, layout, sideOpen }
  } catch {
    return DEFAULT_WORKSPACE
  }
}

export function loadWorkspace(): WorkspaceState {
  try {
    const raw = sessionStorage.getItem(WORKSPACE_KEY)
    if (raw === cachedRaw) return cachedWs
    cachedRaw = raw
    cachedWs = parseWorkspace(raw)
    return cachedWs
  } catch {
    return cachedWs
  }
}

export function saveWorkspace(ws: WorkspaceState): void {
  const raw = JSON.stringify(ws)
  cachedRaw = raw
  cachedWs = ws
  try {
    sessionStorage.setItem(WORKSPACE_KEY, raw)
  } catch {
    // ignore
  }
  for (const listener of wsListeners) listener()
}

const subscribeWorkspace = (listener: () => void) => {
  wsListeners.add(listener)
  return () => wsListeners.delete(listener)
}

export function useWorkspace(): WorkspaceState {
  return useSyncExternalStore(subscribeWorkspace, loadWorkspace, () => DEFAULT_WORKSPACE)
}

export function openSessionInWorkspace(id: string): void {
  const ws = loadWorkspace()
  const openIds = ws.openIds.includes(id) ? ws.openIds : [...ws.openIds, id]
  saveWorkspace({ ...ws, openIds, activeId: id })
}