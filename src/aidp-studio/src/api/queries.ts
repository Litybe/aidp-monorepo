import { QueryClient, useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ApiError, apiGet, apiPost, isUnreachable } from './http'
import type { ProviderQuotas } from '../lib/quotas'
import { showToast } from '../lib/toast'
import type { DispatcherBudget, GatewayStatus, InboxEntry, Project, RateLimitSnapshot } from './types'

/** Every query key of the app. Prefix keys (`budget`) invalidate all the queries they start. */
export const queryKeys = {
  gatewayStatus: ['gateway', 'status'] as const,
  budget: ['budget'] as const,
  dispatcherBudget: ['budget', 'dispatcher'] as const,
  rateLimitHistory: ['budget', 'rate-limit'] as const,
  dispatcher: ['dispatcher'] as const,
  inbox: ['inbox'] as const,
  projects: ['projects'] as const,
  tickets: ['tickets'] as const,
  flows: ['flows'] as const,
  flow: (key: string) => ['flow', key] as const,
  sessions: ['sessions'] as const,
  queue: ['queue'] as const,
  usage: ['usage'] as const,
  providerQuotas: ['usage', 'provider-quotas'] as const,
  prs: ['prs'] as const,
  automations: ['automations'] as const,
  agentTools: (cwd: string) => ['agent-tools', cwd] as const,
  runs: ['runs'] as const,
  worktrees: ['worktrees'] as const,
  presets: ['presets'] as const,
}

const MAX_RETRIES = 2
const RETRY_DELAY_MS = 1000
/** Unused data stays 60 s; data older than 60 s is refetched when a page mounts it (SSE invalidates sooner). */
const CACHE_TIME_MS = 60_000

/** Data lives by the SSE stream and goes stale after 60 s; no polling, no refetch on focus. */
export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: CACHE_TIME_MS,
        gcTime: CACHE_TIME_MS,
        refetchOnWindowFocus: false,
        refetchOnReconnect: false,
        refetchOnMount: true,
        retry: (failures, error) => !isUnreachable(error) && failures < MAX_RETRIES,
        retryDelay: RETRY_DELAY_MS,
      },
    },
  })
}

export const statusQuery = {
  queryKey: queryKeys.gatewayStatus,
  queryFn: ({ signal }: { signal: AbortSignal }) => apiGet<GatewayStatus>('/gateway/status', signal),
}

export function useGatewayStatus<T>(select: (status: GatewayStatus) => T) {
  return useQuery({ ...statusQuery, select })
}

export const dispatcherBudgetQuery = {
  queryKey: queryKeys.dispatcherBudget,
  queryFn: ({ signal }: { signal: AbortSignal }) => apiGet<DispatcherBudget>('/dispatcher/budget', signal),
}

export function useDispatcherBudget<T>(select: (budget: DispatcherBudget) => T) {
  return useQuery({ ...dispatcherBudgetQuery, select })
}

/** The last persisted snapshot, read only when the daemon has no live one. */
export function useLastRateLimit(enabled: boolean) {
  return useQuery({
    queryKey: queryKeys.rateLimitHistory,
    queryFn: ({ signal }) => apiGet<RateLimitSnapshot[]>('/usage/rate-limit?limit=1', signal),
    select: (history: RateLimitSnapshot[]) => history[0] ?? null,
    enabled,
  })
}

const providerQuotasQuery = {
  queryKey: queryKeys.providerQuotas,
  queryFn: ({ signal }: { signal: AbortSignal }) =>
    apiGet<ProviderQuotas>('/usage/provider-quotas', signal).catch((error: unknown): ProviderQuotas => {
      if (error instanceof ApiError && error.status === 404) return { providers: [], subscriptions: [] }
      throw error
    }),
  // eslint-disable-next-line no-restricted-syntax -- safety fallback when the dispatcher loop is paused or an older daemon does not emit usage.quotas_updated
  refetchInterval: 60_000,
}

const REFRESH_QUOTAS_MUTATION_KEY = ['usage', 'provider-quotas', 'refresh'] as const

/** Provider quotas; an older daemon answers 404: no data. */
export function useProviderQuotas() {
  return useQuery({ ...providerQuotasQuery, select: (data: ProviderQuotas) => data.providers })
}

/** Per-subscription quotas aggregated by the daemon; same request as `useProviderQuotas`. */
export function useSubscriptionQuotas() {
  return useQuery({ ...providerQuotasQuery, select: (data: ProviderQuotas) => data.subscriptions ?? [] })
}

/** Forces the daemon to bypass its 60 s quota cache, updates the cache and re-evaluates the dispatcher. */
export function useRefreshQuotas() {
  const queryClient = useQueryClient()
  const inFlight = useIsMutating({ mutationKey: REFRESH_QUOTAS_MUTATION_KEY }) > 0
  const mutation = useMutation({
    mutationKey: REFRESH_QUOTAS_MUTATION_KEY,
    retry: false,
    mutationFn: () => apiPost<ProviderQuotas>('/usage/provider-quotas/refresh'),
    onSuccess: (data) => {
      if (data) queryClient.setQueryData(queryKeys.providerQuotas, data)
      else void queryClient.invalidateQueries({ queryKey: queryKeys.providerQuotas })
      void queryClient.invalidateQueries({ queryKey: queryKeys.budget })
      void queryClient.invalidateQueries({ queryKey: queryKeys.dispatcher })
      void queryClient.invalidateQueries({ queryKey: queryKeys.gatewayStatus })
    },
    onError: (error) => {
      const message = error instanceof Error ? error.message : String(error)
      showToast(`Actualisation des quotas impossible : ${message}`)
    },
  })
  return { ...mutation, isPending: mutation.isPending || inFlight }
}

/** Kinds that wait for a decision; a plain running session does not. */
export function needsDecision(entry: InboxEntry): boolean {
  return entry.kind !== 'runningSession'
}

export function countInbox(entries: InboxEntry[]): number {
  return entries.filter(needsDecision).length
}

/** The one inbox request: the page, the badge count and the total all read this key. */
export const inboxQuery = {
  queryKey: queryKeys.inbox,
  queryFn: ({ signal }: { signal: AbortSignal }) => apiGet<InboxEntry[]>('/inbox', signal),
}

export function useProjects() {
  return useQuery({
    queryKey: queryKeys.projects,
    queryFn: ({ signal }) => apiGet<Project[]>('/projects', signal),
  })
}

/** `GET /api/dispatcher`: the persisted dispatcher state (camelCase). */
export interface DispatcherState {
  mode: 'normal' | 'waiting' | 'paused' | string
  paused: boolean
  waitUntil: string | null
  lastTickAt: string
  lastReason: string
  /** `bugUsed` / `bugMax`: the bug lane; absent on a daemon that predates it. */
  slots: { used: number; max: number; testUsed: number; testMax: number; bugUsed?: number; bugMax?: number }
  running: { key: string; sessionId: string; project: string; startedAt: string }[]
}

export function useDispatcherState<T>(select: (state: DispatcherState) => T) {
  return useQuery({
    queryKey: queryKeys.dispatcher,
    queryFn: ({ signal }) => apiGet<DispatcherState>('/dispatcher', signal),
    select,
  })
}

/** Manual pause (state) or budget pause (verdict). */
export function useDispatcherPaused(): boolean {
  const manual = useDispatcherState(selectStatePaused).data === true
  const budget = useDispatcherBudget(selectBudgetPaused).data === true
  return manual || budget
}

const selectStatePaused = (state: DispatcherState) => state.paused
const selectBudgetPaused = (budget: DispatcherBudget) => budget.verdict.verdict === 'paused'
