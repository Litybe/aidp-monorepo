import type { SessionSearchRole } from '../../api/generated/SessionSearchRole'

export interface SearchFilters {
  q: string
  providers: string[]
  projects: string[]
  days: number | null
  roles: SessionSearchRole[]
  limit: number
  offset: number
}

export const DEFAULT_SEARCH_FILTERS: SearchFilters = {
  q: '',
  providers: [],
  projects: [],
  days: null,
  roles: [],
  limit: 20,
  offset: 0,
}

export const ROLE_LABEL: Record<SessionSearchRole, string> = {
  user: 'Vous',
  assistant: 'Agent',
  tool: 'Outil',
}

export interface ExcerptSegment {
  text: string
  hit: boolean
}

/** Splits an excerpt into plain and matched segments for `<mark>` rendering. */
export function splitHighlightSegments(excerpt: string, query: string): ExcerptSegment[] {
  const terms = query
    .trim()
    .split(/\s+/)
    .map((t) => t.trim())
    .filter(Boolean)
  if (!excerpt || terms.length === 0) return [{ text: excerpt, hit: false }]

  const escaped = terms.map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
  const regex = new RegExp(`(${escaped.join('|')})`, 'gi')
  const out: ExcerptSegment[] = []
  let last = 0
  for (const match of excerpt.matchAll(regex)) {
    const idx = match.index ?? 0
    if (idx > last) out.push({ text: excerpt.slice(last, idx), hit: false })
    if (match[0]) out.push({ text: match[0], hit: true })
    last = idx + match[0].length
  }
  if (last < excerpt.length) out.push({ text: excerpt.slice(last), hit: false })
  return out.length > 0 ? out : [{ text: excerpt, hit: false }]
}

/** Builds the query string for `GET /api/sessions/search`. */
export function buildSearchQueryString(filters: SearchFilters): string {
  const params = new URLSearchParams()
  if (filters.q.trim()) params.set('q', filters.q.trim())
  if (filters.providers.length > 0) params.set('provider', filters.providers.join(','))
  if (filters.projects.length > 0) params.set('project', filters.projects.join(','))
  if (filters.days !== null) params.set('days', String(filters.days))
  if (filters.roles.length > 0) params.set('role', filters.roles.join(','))
  params.set('limit', String(filters.limit))
  if (filters.offset > 0) params.set('offset', String(filters.offset))
  return params.toString()
}

/** Formats an ISO date string into a compact French relative label. */
export function formatSearchDate(iso: string, nowMs = Date.now()): string {
  const ms = Date.parse(iso)
  if (!Number.isFinite(ms)) return ''
  const diff = Math.max(0, nowMs - ms)
  const dayMs = 86_400_000
  if (diff < dayMs) return 'aujourd’hui'
  const days = Math.floor(diff / dayMs)
  if (days === 1) return 'hier'
  if (days < 30) return `il y a ${days} j`
  return new Date(ms).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })
}

/** Formats a hit epoch-ms timestamp for the right column of a hit row. */
export function formatHitTimestamp(ts: number | null, nowMs = Date.now()): string {
  if (ts === null || !Number.isFinite(ts)) return ''
  const d = new Date(ts)
  const time = d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })
  const now = new Date(nowMs)
  const sameDay = d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth() && d.getDate() === now.getDate()
  if (sameDay) return time
  return `${d.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })} ${time}`
}
