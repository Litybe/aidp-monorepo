import type { QueryClient } from '@tanstack/react-query'
import { flowQuery, inboxQuery, queueQuery, ticketQuery, ticketsQuery } from '../api/f1queries'
import { dispatcherBudgetQuery } from '../api/queries'
import { IS_DESK } from '../api/base'

/** Lazy chunk of each page; the router and the prefetch share these loaders (one import each). */
export const PAGE_LOADERS = {
  '/': () => import('./home/HomePage'),
  '/board': () => import('./board/BoardPage'),
  '/diff': () => import('./diff/DiffPage'),
  '/issue/$key': () => import('./issue/IssuePage'),
  '/inbox': () => import('./inbox/InboxPage'),
  '/agents': () => import('./agents/AgentsPage'),
  '/terminals': IS_DESK ? () => import('./terminals/TerminalsPage') : () => Promise.reject(new Error('Terminaux : Desk uniquement')),
  '/dev': IS_DESK ? () => import('./dev/DevPage') : () => Promise.reject(new Error('Dev : Desk uniquement')),
  '/sessions': () => import('./sessions/SessionsPage'),
  '/sessions/new': () => import('./sessions/NewSessionPage'),
  '/sessions/$id': () => import('./sessions/SessionPage'),
  '/search': () => import('./search/SearchPage'),
  '/unity': () => import('./unity/UnityPage'),
  '/budget': () => import('./budget/BudgetPage'),
  '/memory': () => import('./memory/MemoryPage'),
  '/art': () => import('./art/ArtPage'),
  '/atelier': () => import('./atelier/AtelierPage'),
  '/settings': () => import('./settings/SettingsPage'),
} as const

/** Main (never secondary) queries of a page, warmed on hover and idle. */
const MAIN_QUERIES: Record<string, (client: QueryClient) => void> = {
  '/': (client) => {
    void client.prefetchQuery(ticketsQuery)
    void client.prefetchQuery(inboxQuery)
  },
  '/board': (client) => {
    void client.prefetchQuery(ticketsQuery)
    void client.prefetchQuery(queueQuery)
  },
  '/inbox': (client) => {
    void client.prefetchQuery(inboxQuery)
  },
  '/budget': (client) => {
    void client.prefetchQuery(dispatcherBudgetQuery)
  },
}

/** Pages whose chunk is fetched once the first page has rendered. */
export const IDLE_PAGES = ['/board', '/', '/inbox', '/sessions', '/budget'] as const

/** Downloads the chunk of `to` and, when it has one, starts its main queries. Errors are ignored. */
export function prefetchPage(to: string, client?: QueryClient): void {
  const load = (PAGE_LOADERS as Record<string, (() => Promise<unknown>) | undefined>)[to]
  if (load) void load().catch(() => {})
  // prefetchQuery skips fresh data, so a warm cache costs nothing.
  if (client) MAIN_QUERIES[to]?.(client)
}

/** Warms the issue chunk plus its ticket (and active flow, if any) before the click. */
export function prefetchIssue(key: string, client: QueryClient, hasFlow = false): void {
  prefetchPage('/issue/$key')
  void client.prefetchQuery(ticketQuery(key))
  if (hasFlow) void client.prefetchQuery(flowQuery(key))
}

type IdleWindow = Window & { requestIdleCallback?: (callback: () => void, options?: { timeout: number }) => number }

/** After the first render, once the browser is idle: the chunks of the main pages. */
export function prefetchMainPagesWhenIdle(): void {
  const run = () => IDLE_PAGES.forEach((to) => prefetchPage(to))
  const idle = (window as IdleWindow).requestIdleCallback
  if (idle) idle.call(window, run, { timeout: 5000 })
  else setTimeout(run, 1500)
}
