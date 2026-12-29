import { IS_DESK } from '../api/base'
import type { IconName } from './ui/Icon'

export interface NavItem {
  to: '/' | '/board' | '/inbox' | '/agents' | '/sessions' | '/search' | '/terminals' | '/dev' | '/unity' | '/budget' | '/memory' | '/art' | '/atelier' | '/settings'
  label: string
  icon: IconName
  /** Second key of the `g` chord (`g b` opens the board). */
  key: string
  /** Shown as a badge: inbox items, memory proposals. */
  badge?: 'inbox' | 'memory'
}

export interface NavGroup {
  label: string
  items: readonly NavItem[]
}

/** Primary navigation groups shown in the unified sidebar (Pilotage, Projet). */
export const NAV_GROUPS: readonly NavGroup[] = [
  {
    label: 'Pilotage',
    items: [
      { to: '/', label: 'Accueil', icon: 'home', key: 'h' },
      { to: '/board', label: 'Board', icon: 'board', key: 'b' },
      { to: '/inbox', label: 'Inbox', icon: 'inbox', key: 'i', badge: 'inbox' },
      { to: '/agents', label: 'Agents', icon: 'bot', key: 'g' },
    ],
  },
  {
    label: 'Projet',
    items: [
      { to: '/unity', label: 'Unity', icon: 'unity', key: 'u' },
      { to: '/art', label: 'Art', icon: 'art', key: 'a' },
      { to: '/memory', label: 'Mémoire', icon: 'memory', key: 'm', badge: 'memory' },
      { to: '/budget', label: 'Budget', icon: 'budget', key: '$' },
      { to: '/atelier', label: 'Atelier', icon: 'plug', key: 'l' },
    ],
  },
]

/** Routes outside the top nav groups (Sessions section, Desk terminals, footer Settings) kept for palette, chords & mobile. */
const EXTRA_NAV_ITEMS: readonly NavItem[] = [
  { to: '/sessions', label: 'Sessions', icon: 'sparkles', key: 'c' },
  { to: '/search', label: 'Recherche', icon: 'search', key: 'f' },
  ...(IS_DESK ? [{ to: '/terminals', label: 'Terminaux', icon: 'terminal', key: 't' } as const, { to: '/dev', label: 'Dev', icon: 'bolt', key: 'v' } as const] : []),
  { to: '/settings', label: 'Réglages', icon: 'settings', key: 's' },
]

export const NAV_ITEMS: readonly NavItem[] = [...NAV_GROUPS.flatMap((group) => group.items), ...EXTRA_NAV_ITEMS]

/** Sidebar, always visible: Accueil then Board. */
export const SIDEBAR_PRIMARY_ITEMS = NAV_ITEMS.filter((item) => item.to === '/' || item.to === '/board')
/** Sidebar, behind « Plus d'options »: every other page. */
export const SIDEBAR_MORE_ITEMS = NAV_ITEMS.filter((item) => !SIDEBAR_PRIMARY_ITEMS.includes(item))

/** The three routes + « Plus… » of the phone tab bar (4 entries); the rest sits behind « Plus… ». */
export const TAB_ITEMS = NAV_ITEMS.filter((item) => ['/', '/board', '/sessions'].includes(item.to))
export const MORE_ITEMS = NAV_ITEMS.filter((item) => !TAB_ITEMS.includes(item))

/** Title of the page at `pathname`, for the top bar and the document title. */
export function pageTitle(pathname: string): string {
  if (pathname.startsWith('/issue/')) return 'Issue'
  if (pathname.startsWith('/sessions/')) return 'Session'
  if (pathname.startsWith('/diff')) return 'Diff'
  return NAV_ITEMS.find((item) => item.to === pathname)?.label ?? 'aidp-studio'
}
