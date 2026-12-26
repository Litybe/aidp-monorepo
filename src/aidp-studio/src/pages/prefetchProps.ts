import type { QueryClient } from '@tanstack/react-query'
import { prefetchIssue, prefetchPage } from './loaders'

/** Hover and focus handlers of a navigation link: its chunk and main queries load before the click. */
export function prefetchProps(to: string, client: QueryClient) {
  const warm = () => prefetchPage(to, client)
  return { onMouseEnter: warm, onFocus: warm, onTouchStart: warm }
}

/** Hover and focus handlers for a ticket link or card: warms the issue chunk and its queries. */
export function prefetchIssueProps(key: string, client: QueryClient, hasFlow = false) {
  const warm = () => prefetchIssue(key, client, hasFlow)
  return { onMouseEnter: warm, onFocus: warm, onTouchStart: warm }
}
