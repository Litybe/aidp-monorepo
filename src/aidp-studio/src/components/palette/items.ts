import type { Ticket } from '../../api/types'
import { ticketNumber } from '../../pages/board/columns'
import { NAV_ITEMS, type NavItem } from '../nav'
import type { IconName } from '../ui/Icon'

export type PaletteAction = 'sync' | 'dispatcher' | 'new-run' | 'toggle-theme'

export interface PaletteSession {
  id: string
  title: string
  hint: string
}

export interface PaletteWorktree {
  key: string
  branch: string
  path: string
}

export type PaletteItem =
  | { kind: 'page'; id: string; label: string; icon: IconName; hint: string; to: NavItem['to'] }
  | { kind: 'action'; id: string; label: string; icon: IconName; hint: string; action: PaletteAction }
  | { kind: 'session'; id: string; label: string; icon: IconName; hint: string; sessionId: string }
  | { kind: 'worktree'; id: string; label: string; icon: IconName; hint: string; ticketKey: string }
  | { kind: 'ticket'; id: string; label: string; icon: IconName; hint: string; ticketKey: string }
  | { kind: 'search-sessions'; id: string; label: string; icon: 'search'; hint: string; query: string }

export const MAX_TICKETS = 8

function normalize(text: string): string {
  return text
    .toLowerCase()
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
}

/** Every word of the query appears somewhere in the text (accents and case ignored). */
export function matches(query: string, text: string): boolean {
  const haystack = normalize(text)
  return normalize(query)
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => haystack.includes(word))
}

export function pageItems(): PaletteItem[] {
  return NAV_ITEMS.map((item) => ({
    kind: 'page',
    id: `page:${item.to}`,
    label: item.label,
    icon: item.icon,
    hint: `g ${item.key}`,
    to: item.to,
  }))
}

export function actionItems(dispatcherPaused: boolean, theme: 'dark' | 'light' = 'dark'): PaletteItem[] {
  return [
    { kind: 'action', id: 'action:new-run', label: 'Nouveau run…', icon: 'play', hint: 'action', action: 'new-run' },
    { kind: 'action', id: 'action:sync', label: 'Synchroniser GitHub', icon: 'github', hint: 'action', action: 'sync' },
    {
      kind: 'action',
      id: 'action:dispatcher',
      label: dispatcherPaused ? 'Reprendre le dispatcher' : 'Mettre le dispatcher en pause',
      icon: dispatcherPaused ? 'play' : 'pause',
      hint: 'action',
      action: 'dispatcher',
    },
    {
      kind: 'action',
      id: 'action:theme',
      label: theme === 'dark' ? 'Passer en thème clair' : 'Passer en thème sombre',
      icon: 'sparkles',
      hint: 'thème',
      action: 'toggle-theme',
    },
  ]
}

export function sessionItems(sessions: readonly PaletteSession[]): PaletteItem[] {
  return sessions.map((s) => ({
    kind: 'session',
    id: `session:${s.id}`,
    label: s.title,
    icon: 'chat',
    hint: s.hint,
    sessionId: s.id,
  }))
}

export function worktreeItems(worktrees: readonly PaletteWorktree[]): PaletteItem[] {
  return worktrees.map((w) => ({
    kind: 'worktree',
    id: `worktree:${w.key}`,
    label: w.branch || w.key,
    icon: 'branch',
    hint: w.path,
    ticketKey: w.key,
  }))
}

export function ticketItems(tickets: readonly Ticket[], query: string): PaletteItem[] {
  const trimmed = query.trim()
  if (trimmed === '') return []
  const wanted = trimmed.replace(/^#/, '')
  const out: PaletteItem[] = []
  for (const ticket of tickets) {
    const number = ticketNumber(ticket)
    if (!(number.replace(/^#/, '').startsWith(wanted) || matches(trimmed, `${number} ${ticket.summary}`))) continue
    out.push({
      kind: 'ticket',
      id: `ticket:${ticket.key}`,
      label: ticket.summary,
      icon: 'doc',
      hint: number,
      ticketKey: ticket.key,
    })
    if (out.length >= MAX_TICKETS) break
  }
  return out
}

/** The list the palette shows for `query`: actions, active sessions, worktrees, pages, then matching tickets. */
export function buildItems(
  query: string,
  tickets: readonly Ticket[],
  dispatcherPaused: boolean,
  theme: 'dark' | 'light' = 'dark',
  sessions: readonly PaletteSession[] = [],
  worktrees: readonly PaletteWorktree[] = [],
): PaletteItem[] {
  const fixed = [
    ...actionItems(dispatcherPaused, theme),
    ...sessionItems(sessions),
    ...worktreeItems(worktrees),
    ...pageItems(),
  ]
  const trimmed = query.trim()
  const filtered = trimmed === '' ? fixed : fixed.filter((item) => matches(trimmed, `${item.label} ${item.hint}`))
  const searchEntry: PaletteItem[] =
    trimmed === ''
      ? []
      : [
          {
            kind: 'search-sessions',
            id: 'search-sessions:query',
            label: `Chercher « ${trimmed} » dans les sessions`,
            icon: 'search',
            hint: 'Ctrl Maj F',
            query: trimmed,
          },
        ]
  return [...searchEntry, ...filtered, ...ticketItems(tickets, query)]
}
