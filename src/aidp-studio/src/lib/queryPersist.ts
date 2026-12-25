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
  savedAt: number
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
  return (
    record.v === CACHE_VERSION &&
    typeof record.scope === 'string' &&
    typeof record.savedAt === 'number' &&
    Array.isArray(record.entries)
  )
}

/** Removes the persisted snapshot (server address or token changed, logout). */
export function clearPersistedQueryCache(): void {
  writeStored(STORAGE_KEY, null)
}

/**
 * Hydrates key list queries from the last persisted snapshot if it belongs to the same
 * daemon/token scope and is within the TTL. Entries keep their original `dataUpdatedAt`, so
 * stale data renders immediately and refreshes silently once the daemon answers.
 */
export function hydrateQueryCache(queryClient: QueryClient, now: () => number = Date.now): number {
  const raw = readStoredJson(STORAGE_KEY)
  if (!isValidEnvelope(raw)) return 0
  if (raw.scope !== currentScope() || now() - raw.savedAt > CACHE_TTL_MS || now() < raw.savedAt) {
    clearPersistedQueryCache()
    return 0
  }
  let count = 0
  for (const entry of raw.entries) {
    if (
      !entry ||
      !Array.isArray(entry.queryKey) ||
      !isPersistedKey(entry.queryKey) ||
      entry.data === undefined ||
      typeof entry.dataUpdatedAt !== 'number'
    ) {
      continue
    }
    queryClient.setQueryData(entry.queryKey, entry.data, { updatedAt: entry.dataUpdatedAt })
    count++
  }
  return count
}

/** Serializes matching successful queries to `localStorage` if under the size budget. */
export function saveQueryCache(queryClient: QueryClient, now: () => number = Date.now): void {
  const entries: StoredEntry[] = []
  for (const query of queryClient.getQueryCache().getAll()) {
    if (query.state.status !== 'success' || query.state.data === undefined) continue
    if (!isPersistedKey(query.queryKey)) continue
    entries.push({
      queryKey: query.queryKey,
      data: query.state.data,
      dataUpdatedAt: query.state.dataUpdatedAt,
    })
  }
  if (entries.length === 0) return
  const payload: StoredQueryCache = { v: CACHE_VERSION, scope: currentScope(), savedAt: now(), entries }
  let serialized: string
  try {
    serialized = JSON.stringify(payload)
  } catch {
    return
  }
  if (serialized.length > MAX_BYTES) return
  writeStored(STORAGE_KEY, serialized)
}

/** Keeps the persisted snapshot updated (debounced) and flushes before the app goes background. */
export function persistQueryCache(queryClient: QueryClient): () => void {
  let timer: ReturnType<typeof setTimeout> | null = null
  const clear = () => {
    if (timer !== null) {
      clearTimeout(timer)
      timer = null
    }
  }
  const flush = () => {
    clear()
    saveQueryCache(queryClient)
  }
  const schedule = () => {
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
