import { useQuery } from '@tanstack/react-query'
import { apiGet } from '../../api/client'
import type { StructuredDiff } from '../../api/generated/StructuredDiff'
import type { PrDetailSummary } from './diffModel'

const NO_RETRY = { retry: false } as const

export const diffKeys = {
  pr: (repo: string, number: number) => ['diff', 'pr', repo, number] as const,
  session: (sessionId: string) => ['diff', 'session', sessionId] as const,
  detail: (repo: string, number: number) => ['diff', 'detail', repo, number] as const,
}

export function useStructuredDiff(repo: string | undefined, number: number | undefined, sessionId: string | undefined) {
  const isPr = Boolean(repo && number)
  const enabled = isPr || Boolean(sessionId)
  return useQuery({
    queryKey: isPr ? diffKeys.pr(repo ?? '', number ?? 0) : diffKeys.session(sessionId ?? ''),
    queryFn: ({ signal }) =>
      isPr
        ? apiGet<StructuredDiff>(`/prs/diff?repo=${encodeURIComponent(repo ?? '')}&number=${number ?? 0}`, signal)
        : apiGet<StructuredDiff>(`/sessions/${encodeURIComponent(sessionId ?? '')}/diff`, signal),
    enabled,
    ...NO_RETRY,
  })
}

export function usePrThreads(repo: string | undefined, number: number | undefined) {
  const enabled = Boolean(repo && number)
  return useQuery({
    queryKey: diffKeys.detail(repo ?? '', number ?? 0),
    queryFn: ({ signal }) => apiGet<PrDetailSummary>(`/prs/detail?repo=${encodeURIComponent(repo ?? '')}&number=${number ?? 0}`, signal),
    enabled,
    ...NO_RETRY,
  })
}
