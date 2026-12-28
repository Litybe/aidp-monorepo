import { useQuery } from '@tanstack/react-query'
import { apiGet, apiSend } from '../../api/http'
import type { PrDetail } from '../../api/generated/PrDetail'
import type { StructuredDiff } from '../../api/generated/StructuredDiff'
import type { DiffScope } from './diffModel'

const NO_RETRY = { retry: false } as const

export const diffKeys = {
  pr: (repo: string, number: number) => ['diff', 'pr', repo, number] as const,
  session: (sessionId: string, scope: DiffScope = 'uncommitted') => ['diff', 'session', sessionId, scope] as const,
  detail: (repo: string, number: number) => ['diff', 'detail', repo, number] as const,
}

export function useStructuredDiff(repo: string | undefined, number: number | undefined, sessionId: string | undefined, scope: DiffScope = 'uncommitted') {
  const isPr = Boolean(repo && number)
  const enabled = isPr || Boolean(sessionId)
  return useQuery({
    queryKey: isPr ? diffKeys.pr(repo ?? '', number ?? 0) : diffKeys.session(sessionId ?? '', scope),
    queryFn: ({ signal }) =>
      isPr
        ? apiGet<StructuredDiff>(`/prs/diff?repo=${encodeURIComponent(repo ?? '')}&number=${number ?? 0}`, signal)
        : apiGet<StructuredDiff>(`/sessions/${encodeURIComponent(sessionId ?? '')}/diff?scope=${scope}`, signal),
    enabled,
    ...NO_RETRY,
  })
}

export function usePrThreads(repo: string | undefined, number: number | undefined) {
  const enabled = Boolean(repo && number)
  return useQuery({
    queryKey: diffKeys.detail(repo ?? '', number ?? 0),
    queryFn: ({ signal }) => apiGet<PrDetail>(`/prs/detail?repo=${encodeURIComponent(repo ?? '')}&number=${number ?? 0}`, signal),
    enabled,
    ...NO_RETRY,
  })
}

const gitOp = (sessionId: string, op: string, body: object) => apiSend<{ ok?: boolean; summary?: string }>('POST', `/sessions/${encodeURIComponent(sessionId)}/git/${op}`, body)

export const stageSessionFile = (sessionId: string, path: string) => gitOp(sessionId, 'stage', { path })
export const unstageSessionFile = (sessionId: string, path: string) => gitOp(sessionId, 'unstage', { path })
export const revertSessionFile = (sessionId: string, path: string) => gitOp(sessionId, 'revert', { path })
export const commitSession = (sessionId: string, message: string) => gitOp(sessionId, 'commit', { message })
