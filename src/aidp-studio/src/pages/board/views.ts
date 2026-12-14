import type { Ticket, TicketRoute } from '../../api/types'
import { columnOf, COLUMNS, isKind, matchesFilters, NO_FILTERS, ROUTE_ICON, ticketNumber, type Filters } from './columns'

// Pure logic of the board views: Kanban / Liste / Roadmap, sorting, grouping, saved views.

export type ViewId = 'kanban' | 'list' | 'roadmap'

export const VIEWS: readonly { id: ViewId; label: string }[] = [
  { id: 'kanban', label: 'Kanban' },
  { id: 'list', label: 'Liste' },
  { id: 'roadmap', label: 'Roadmap' },
]

export function isViewId(value: unknown): value is ViewId {
  return VIEWS.some((view) => view.id === value)
}

/** Stored view id; anything unknown falls back to the Kanban. */
export function parseView(raw: string | null): ViewId {
  const json = parseJson(raw)
  return isViewId(json) ? json : isViewId(raw) ? raw : 'kanban'
}

function parseJson(raw: string | null): unknown {
  if (!raw) return null
  try {
    return JSON.parse(raw)
  } catch {
    return null
  }
}

const str = (value: unknown): string => (typeof value === 'string' ? value : '')

/** Filters from untrusted data: every field is checked, the rest is dropped. */
export function sanitizeFilters(value: unknown): Filters {
  if (!value || typeof value !== 'object') return NO_FILTERS
  const raw = value as { route?: unknown; milestone?: unknown; label?: unknown; query?: unknown; kind?: unknown }
  const route = str(raw.route)
  return {
    route: route in ROUTE_ICON ? (route as TicketRoute) : '',
    milestone: str(raw.milestone),
    label: str(raw.label),
    query: str(raw.query),
    kind: isKind(raw.kind) ? raw.kind : 'all',
  }
}

export const parseFilters = (raw: string | null): Filters => sanitizeFilters(parseJson(raw))

export interface SavedView {
  name: string
  view: ViewId
  filters: Filters
}

const MAX_SAVED = 20

/** Saved views from localStorage: corrupted entries are skipped, names are unique and non-empty. */
export function parseSavedViews(raw: string | null): SavedView[] {
  const data = parseJson(raw)
  if (!Array.isArray(data)) return []
  const seen = new Set<string>()
  const views: SavedView[] = []
  for (const item of data) {
    if (!item || typeof item !== 'object') continue
    const entry = item as { name?: unknown; view?: unknown; filters?: unknown }
    const name = str(entry.name).trim()
    if (!name || seen.has(name) || !isViewId(entry.view)) continue
    seen.add(name)
    views.push({ name, view: entry.view, filters: sanitizeFilters(entry.filters) })
  }
  return views.slice(0, MAX_SAVED)
}

/** Adds a view, or replaces the one with the same name; a blank name changes nothing. */
export function upsertView(views: readonly SavedView[], next: SavedView): SavedView[] {
  const name = next.name.trim()
  if (!name) return [...views]
  const view = { ...next, name }
  return views.some((v) => v.name === name) ? views.map((v) => (v.name === name ? view : v)) : [...views, view].slice(-MAX_SAVED)
}

export const removeView = (views: readonly SavedView[], name: string): SavedView[] => views.filter((v) => v.name !== name)

// --- List ---

export type SortKey = 'key' | 'title' | 'column' | 'route' | 'milestone' | 'priority'
export interface Sort {
  key: SortKey
  dir: 'asc' | 'desc'
}

const PRIORITY_RANK: Record<string, number> = { critical: 0, urgent: 0, highest: 0, high: 1, medium: 2, normal: 2, low: 3, lowest: 4 }

/** Rank of a priority (0 = most urgent): known names, else `P0`…`P4`, else last. */
export function priorityRank(priority: string | undefined): number {
  const p = (priority ?? '').trim().toLowerCase()
  if (p in PRIORITY_RANK) return PRIORITY_RANK[p] ?? 9
  const digit = /^p(\d)$/.exec(p)
  return digit ? Number(digit[1]) : 9
}

export function columnLabel(ticket: Ticket): string {
  const id = columnOf(ticket)
  return COLUMNS.find((c) => c.id === id)?.label ?? (isDone(ticket) ? 'Terminé' : ticket.status)
}

function numberOf(ticket: Ticket): number {
  return Number(ticketNumber(ticket).replace(/\D/g, '')) || 0
}

function compare(a: Ticket, b: Ticket, key: SortKey): number {
  switch (key) {
    case 'key':
      return numberOf(a) - numberOf(b)
    case 'title':
      return a.summary.localeCompare(b.summary, 'fr')
    case 'column':
      return COLUMNS.findIndex((c) => c.id === columnOf(a)) - COLUMNS.findIndex((c) => c.id === columnOf(b))
    case 'route':
      return (a.route ?? '').localeCompare(b.route ?? '')
    case 'milestone':
      return (a.milestone?.title ?? '\uffff').localeCompare(b.milestone?.title ?? '\uffff', 'fr')
    case 'priority':
      return priorityRank(a.priority) - priorityRank(b.priority)
  }
}

/** A sorted copy; ties keep the number order so the result is stable. */
export function sortTickets(tickets: readonly Ticket[], sort: Sort): Ticket[] {
  const sign = sort.dir === 'asc' ? 1 : -1
  return [...tickets].sort((a, b) => sign * compare(a, b, sort.key) || numberOf(a) - numberOf(b))
}

/** The list shows what the board shows: filtered tickets that have a column. */
export function listTickets(tickets: readonly Ticket[], filters: Filters, sort: Sort): Ticket[] {
  return sortTickets(
    tickets.filter((t) => columnOf(t) && matchesFilters(t, filters)),
    sort,
  )
}

// --- Roadmap ---

export function isDone(ticket: Ticket): boolean {
  return ticket.status === 'done' || (ticket.labels ?? []).includes('aidp:done')
}

export interface MilestoneGroup {
  /** Null: tickets without a milestone. */
  title: string | null
  dueOn: string | null
  tickets: Ticket[]
  done: number
  total: number
}

const time = (iso: string | null): number => {
  const t = iso ? Date.parse(iso) : NaN
  return Number.isNaN(t) ? Infinity : t
}

/** Tickets grouped by milestone, by due date (undated, then title), « sans jalon » last; cancelled tickets are left out. */
export function roadmap(tickets: readonly Ticket[], filters: Filters): MilestoneGroup[] {
  const groups = new Map<string | null, MilestoneGroup>()
  for (const ticket of tickets) {
    const hidden = ticket.status === 'cancelled' || (ticket.labels ?? []).includes('aidp:skip')
    if (hidden || !matchesFilters(ticket, filters)) continue
    const title = ticket.milestone?.title || null
    let group = groups.get(title)
    if (!group) {
      group = { title, dueOn: title ? (ticket.milestone?.dueOn ?? null) : null, tickets: [], done: 0, total: 0 }
      groups.set(title, group)
    }
    group.tickets.push(ticket)
    group.total += 1
    if (isDone(ticket)) group.done += 1
  }
  return [...groups.values()].sort((a, b) => {
    if ((a.title === null) !== (b.title === null)) return a.title === null ? 1 : -1
    return time(a.dueOn) - time(b.dueOn) || (a.title ?? '').localeCompare(b.title ?? '', 'fr')
  })
}
