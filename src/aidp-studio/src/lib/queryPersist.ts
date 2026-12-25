import type { QueryClient, QueryKey } from '@tanstack/react-query'
import { getToken } from '../api/auth'
import { apiBase } from '../api/base'
import { readStoredJson, writeStored } from './storage'

const STORAGE_KEY = 'aidp-studio.query-cache'
const CACHE_VERSION = 1
const CACHE_TTL_MS = 30 * 60_000
const MAX_BYTES = 512 * 1024
const SAVE_DEBOUNCE_MS = 500

interface StoredEntry {
  queryKey: readonly unknown[]
  data: unknown
  dataUpdatedAt: number
}

interface StoredQueryCache {
  v: number
  scope: string
  entries: StoredEntry[]
}

/** Short non-reversible fingerprint (FNV-1a) so raw tokens never touch `localStorage`. */
function fingerprint(value: string): string {
  let hash = 0x811c9dc5
  for (let i = 0; i < value.length; i++) {
    hash ^= value.charCodeAt(i)
    hash = Math.imul(hash, 0x01000193)
  }
  return (hash >>> 0).toString(16)
}

function currentScope(): string {
  const token = getToken()
  return `${apiBase()}|${token ? fingerprint(token) : ''}`
}

function isPersistedKey(key: QueryKey): boolean {
  const [root, second] = key
  if (root === 'tickets' && second === 'list') return true
  if (root === 'inbox' && key.length === 1) return true
  if (root === 'projects' && key.length === 1) return true
  if (root === 'sessions' && second === 'list') return true
  if (root === 'budget' && second === 'dispatcher') return true
  if (root === 'queue' && second === 'list') return true
  return false
}

function isValidEnvelope(raw: unknown): raw is StoredQueryCache {
  if (typeof raw !== 'object' || raw === null) return false
  const record = raw as Partial<StoredQueryCache>
  return record.v === CACHE_VERSION && typeof record.scope === 'string' && Array.isArray(record.entries)
}

function isFreshEntry(entry: unknown, timestamp: number): entry is StoredEntry {
  if (typeof entry !== 'object' || entry === null) return false
  const candidate = entry as Partial<StoredEntry>
  return (
    Array.isArray(candidate.queryKey) &&
    isPersistedKey(candidate.queryKey) &&
    candidate.data !== undefined &&
    typeof candidate.dataUpdatedAt === 'number' &&
    candidate.dataUpdatedAt <= timestamp &&
    timestamp - candidate.dataUpdatedAt <= CACHE_TTL_MS
  )
}

function readFreshSnapshot(scope: string, timestamp: number): StoredEntry[] {
  const raw = readStoredJson(STORAGE_KEY)
  if (!isValidEnvelope(raw)) return []
  if (raw.scope !== scope) {
    clearPersistedQueryCache()
    return []
  }
  return raw.entries.filter((entry) => isFreshEntry(entry, timestamp))
}

/** Removes the persisted snapshot (server address or token changed, logout). */
export function clearPersistedQueryCache(): void {
  writeStored(STORAGE_KEY, null)
}

/**
 * Hydrates key list queries from the last persisted snapshot if they belong to the same
 * daemon/token scope and are individually within the TTL. Entries keep their original
 * `dataUpdatedAt`, so stale data renders immediately and refreshes silently once the daemon answers.
 */
export function hydrateQueryCache(queryClient: QueryClient, now: () => number = Date.now): number {
  const timestamp = now()
  const fresh = readFreshSnapshot(currentScope(), timestamp)
  if (fresh.length === 0) {
    clearPersistedQueryCache()
    return 0
  }
  for (const entry of fresh) {
    queryClient.setQueryData(entry.queryKey, entry.data, { updatedAt: entry.dataUpdatedAt })
  }
  return fresh.length
}

/**
 * Merges matching fresh queries from memory with still-fresh entries already persisted for the
 * same scope (so GC after 60 s or another tab does not erase unmounted pages). Clears the stored
 * snapshot if the merged payload exceeds the size budget.
 */
export function saveQueryCache(queryClient: QueryClient, now: () => number = Date.now): void {
  const timestamp = now()
  const scope = currentScope()
  const merged = new Map<string, StoredEntry>()
  for (const entry of readFreshSnapshot(scope, timestamp)) {
    merged.set(JSON.stringify(entry.queryKey), entry)
  }
  for (const query of queryClient.getQueryCache().getAll()) {
    if (query.state.status !== 'success' || query.state.data === undefined) continue
    if (!isPersistedKey(query.queryKey)) continue
    const candidate: StoredEntry = {
      queryKey: query.queryKey,
      data: query.state.data,
      dataUpdatedAt: query.state.dataUpdatedAt,
    }
    if (!isFreshEntry(candidate, timestamp)) continue
    const id = JSON.stringify(candidate.queryKey)
    const existing = merged.get(id)
    if (!existing || candidate.dataUpdatedAt >= existing.dataUpdatedAt) merged.set(id, candidate)
  }
  if (merged.size === 0) return
  const payload: StoredQueryCache = { v: CACHE_VERSION, scope, entries: [...merged.values()] }
  let serialized: string
  try {
    serialized = JSON.stringify(payload)
  } catch {
    return
  }
  if (serialized.length > MAX_BYTES) {
    clearPersistedQueryCache()
    return
  }
  writeStored(STORAGE_KEY, serialized)
}

/** Keeps the persisted snapshot updated (debounced) and flushes dirty changes before backgrounding. */
export function persistQueryCache(queryClient: QueryClient): () => void {
  let timer: ReturnType<typeof setTimeout> | null = null
  let dirty = false
  const clear = () => {
    if (timer !== null) {
      clearTimeout(timer)
      timer = null
    }
  }
  const flush = () => {
    clear()
    if (!dirty) return
    dirty = false
    saveQueryCache(queryClient)
  }
  const schedule = () => {
    dirty = true
    if (timer !== null) return
    timer = setTimeout(flush, SAVE_DEBOUNCE_MS)
  }
  const unsubscribe = queryClient.getQueryCache().subscribe((event) => {
    if (event.type === 'updated' && event.action.type === 'success' && isPersistedKey(event.query.queryKey)) {
      schedule()
    }
  })
  const onVisibility = () => {
    if (document.visibilityState === 'hidden') flush()
  }
  const onPageHide = () => flush()
  document.addEventListener('visibilitychange', onVisibility)
  window.addEventListener('pagehide', onPageHide)
  return () => {
    clear()
    unsubscribe()
    document.removeEventListener('visibilitychange', onVisibility)
    window.removeEventListener('pagehide', onPageHide)
  }
}
