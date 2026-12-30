import type { CiTestsReport } from './generated/CiTestsReport'
import type { ProviderSettings } from './types/providers'
import { f2Keys } from './f2Keys'
import { keepPreviousData, type QueryClient, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useCallback, useMemo } from 'react'
import { ApiError, apiGet, isMissing, retryOptional } from './http'
import { authFetch } from './auth'
import { apiBase } from './base'
import type { AgentTools } from './generated/AgentTools'
import type { Automation } from './generated/Automation'
import type { HermesCronJob } from './generated/HermesCronJob'
import type { SessionElement } from './generated/SessionElement'
import type { LaunchDefaults } from './generated/LaunchDefaults'
import type { SessionActivity } from './generated/SessionActivity'
import type { SessionCheckpointsResponse } from './generated/SessionCheckpointsResponse'
import type { SessionFileList } from './generated/SessionFileList'
import type { SessionGit } from './generated/SessionGit'
import { showToast } from '../lib/toast'
import { countInbox, inboxQuery, queryKeys } from './queries'

export { inboxQuery }
import type {
  FlowDoctor,
  FlowRun,
  JournalLine,
  ModelUpdateProposal,
  QueueEntry,
  RunDetail,
  SessionInfo,
  SlashCommandItem,
  Ticket,
  TicketCost,
  TicketCostSummary,
  TicketDetail,
  TicketPr,
} from './types'

/** Keys under `['tickets']`/`['runs']`/`['flow']`, so the SSE prefixes already invalidate them. */
export const f1Keys = {
  tickets: [...queryKeys.tickets, 'list'] as const,
  ticket: (key: string) => [...queryKeys.tickets, 'one', key] as const,
  cost: (key: string) => [...queryKeys.tickets, 'cost', key] as const,
  costs: [...queryKeys.tickets, 'costs'] as const,
  pr: (key: string) => [...queryKeys.tickets, 'pr', key] as const,
  journal: (key: string) => [...queryKeys.flow(key), 'journal'] as const,
  ciTests: (key: string) => [...queryKeys.flow(key), 'ci-tests'] as const,
  doctor: (key: string) => [...queryKeys.flow(key), 'doctor'] as const,
  queue: [...queryKeys.queue, 'list'] as const,
  runFiles: (id: string) => [...queryKeys.runs, 'files', id] as const,
  runFile: (id: string, path: string) => [...queryKeys.runs, 'file', id, path] as const,
  run: (id: string) => [...queryKeys.runs, 'detail', id] as const,
  session: (id: string) => [...queryKeys.sessions, 'one', id] as const,
  remoteSessions: ['remote-sessions'] as const,
  githubRepos: ['github', 'repos'] as const,
  capabilities: ['capabilities'] as const,
  modelUpdate: [...queryKeys.inbox, 'model-update'] as const,
}

/** Optional (C11) routes never retry: a 404 settles at once. */
const NO_RETRY = { retry: false } as const

export const ticketsQuery = {
  queryKey: f1Keys.tickets,
  queryFn: ({ signal }: { signal: AbortSignal }) => apiGet<Ticket[]>('/tickets', signal),
}

export function useTickets() {
  return useQuery(ticketsQuery)
}

export const ticketQuery = (key: string) => ({
  queryKey: f1Keys.ticket(key),
  queryFn: ({ signal }: { signal: AbortSignal }) => apiGet<TicketDetail>(`/tickets/${encodeURIComponent(key)}`, signal),
  retry: (failures: number, error: Error) => !isMissing(error) && failures < 2,
})

export function useTicket(key: string) {
  const client = useQueryClient()
  return useQuery({
    ...ticketQuery(key),
    placeholderData: () => {
      const cached = client.getQueryData<Ticket[]>(f1Keys.tickets)?.find((ticket) => ticket.key === key)
      return cached ? { ticket: cached, body: '' } : undefined
    },
  })
}

export const flowQuery = (key: string) => ({
  queryKey: queryKeys.flow(key),
  queryFn: ({ signal }: { signal: AbortSignal }) => apiGet<FlowRun>(`/flows/${encodeURIComponent(key)}`, signal),
  retry: (failures: number, error: Error) => !isMissing(error) && failures < 2,
})

export function useFlow(key: string) {
  return useQuery(flowQuery(key))
}

/** The latest CI test run of the flow; under the flow key, so flow events refresh it too. */
export function useCiTests(key: string, enabled: boolean) {
  return useQuery({
    queryKey: f1Keys.ciTests(key),
    queryFn: ({ signal }) => apiGet<CiTestsReport | null>(`/flows/${encodeURIComponent(key)}/ci-tests`, signal),
    enabled,
    ...NO_RETRY,
  })
}

export function useJournal(key: string, enabled: boolean) {
  return useQuery({
    queryKey: f1Keys.journal(key),
    queryFn: async ({ signal }) => {
      const body = await apiGet<JournalLine[] | { entries: JournalLine[] }>(
        `/flows/${encodeURIComponent(key)}/journal`,
        signal,
      )
      return Array.isArray(body) ? body : body.entries
    },
    enabled,
    ...NO_RETRY,
  })
}

/** Incidents of the pipeline doctor; a daemon without the route (404, 503) settles at once. */
export function useFlowDoctor(key: string) {
  return useQuery({
    queryKey: f1Keys.doctor(key),
    queryFn: ({ signal }) => apiGet<FlowDoctor>(`/flows/${encodeURIComponent(key)}/doctor`, signal),
    ...NO_RETRY,
  })
}

export const queueQuery = {
  queryKey: f1Keys.queue,
  queryFn: ({ signal }: { signal: AbortSignal }) => apiGet<QueueEntry[]>('/queue', signal),
}

export function useQueue() {
  return useQuery(queueQuery)
}

export function useInbox() {
  return useQuery(inboxQuery)
}

export function useModelUpdate(enabled = true) {
  return useQuery({
    queryKey: f1Keys.modelUpdate,
    queryFn: ({ signal }: { signal: AbortSignal }) => apiGet<ModelUpdateProposal>('/inbox/model-update', signal),
    enabled,
    // eslint-disable-next-line no-restricted-syntax -- background model_bump.py emits no SSE event
    refetchInterval: (query) => (query.state.data?.status === 'applying' ? 2000 : false),
    ...NO_RETRY,
  })
}

export function useSession(id: string | null) {
  return useQuery({
    queryKey: f1Keys.session(id ?? ''),
    queryFn: ({ signal }) => apiGet<SessionInfo>(`/sessions/${encodeURIComponent(id ?? '')}`, signal),
    enabled: id !== null,
    ...NO_RETRY,
  })
}

/** Branch, worktree, CI and PR of the session's `cwd`, refreshed every minute. */
export function useSessionGit(id: string, enabled = true) {
  return useQuery({
    queryKey: [...f1Keys.session(id), 'git'] as const,
    queryFn: ({ signal }) => apiGet<SessionGit>(`/sessions/${encodeURIComponent(id)}/git`, signal),
    enabled,
    // eslint-disable-next-line no-restricted-syntax -- the daemon pushes no git event for a session branch
    refetchInterval: enabled ? 60_000 : false,
    ...NO_RETRY,
  })
}

/** Sub-agents and background runs of a session, refreshed every 3 s while it works and off otherwise. */
export function useSessionActivity(id: string, working: boolean) {
  return useQuery({
    queryKey: [...f1Keys.session(id), 'activity'] as const,
    queryFn: ({ signal }) => apiGet<SessionActivity>(`/sessions/${encodeURIComponent(id)}/activity`, signal),
    // eslint-disable-next-line no-restricted-syntax -- the daemon pushes no activity event
    refetchInterval: working ? 3_000 : false,
    ...NO_RETRY,
  })
}

export interface SessionChangedFile {
  path: string
  status: string
  insertions?: number
  deletions?: number
}

/** Files the session changed in its `cwd` (`?pr=0` skips the `gh` lookup), refreshed every 10 s while live, once otherwise. */
export function useSessionChanges(id: string, live: boolean, enabled = true) {
  return useQuery({
    queryKey: [...f1Keys.session(id), 'changes'] as const,
    queryFn: ({ signal }) => apiGet<{ files: SessionChangedFile[] }>(`/sessions/${encodeURIComponent(id)}/changes?pr=0`, signal),
    enabled,
    // eslint-disable-next-line no-restricted-syntax -- the daemon pushes no git event for the worktree
    refetchInterval: live && enabled ? 10_000 : false,
    ...NO_RETRY,
  })
}

/** The `/` commands of a session; an error or a 404 settles on an empty list. */
export function useSessionCommands(id: string) {
  return useQuery({
    queryKey: [...f1Keys.session(id), 'commands'] as const,
    queryFn: ({ signal }) =>
      apiGet<{ items: SlashCommandItem[] }>(`/sessions/${encodeURIComponent(id)}/commands`, signal).then(
        (r) => r.items,
        (): SlashCommandItem[] => [],
      ),
    staleTime: 60_000,
    ...NO_RETRY,
  })
}

/** The same completion before a session exists, for a new one in `cwd`. */
export function useFolderCommands(cwd: string | undefined) {
  return useQuery({
    queryKey: [...queryKeys.projects, 'commands', cwd ?? ''] as const,
    queryFn: ({ signal }) => apiGet<{ items: SlashCommandItem[] }>(`/sessions/commands?cwd=${encodeURIComponent(cwd ?? '')}`, signal).then((r) => r.items),
    enabled: cwd !== undefined,
    staleTime: 60_000,
    ...NO_RETRY,
  })
}

/** The local branches of the repository at `path`, the checked out one first, those only origin has, and the default one. */
export function useGitBranches(path: string | undefined) {
  return useQuery({
    queryKey: [...queryKeys.projects, 'branches', path ?? ''] as const,
    queryFn: ({ signal }) => apiGet<{ isRepo: boolean; current: string | null; branches: string[]; remoteBranches?: string[]; defaultBranch?: string | null }>(`/git/branches?path=${encodeURIComponent(path ?? '')}`, signal),
    enabled: path !== undefined,
    ...NO_RETRY,
  })
}

/** Bounded relative file listing for `@` mentions; `owner` is `/sessions/<id>` or `/projects/<id>`. */
export function useWorkspaceFiles(owner: string | null, query: string, enabled: boolean) {
  return useQuery({
    queryKey: [...queryKeys.sessions, 'files-list', owner, query] as const,
    queryFn: ({ signal }) => {
      const params = new URLSearchParams({ limit: '15' })
      if (query) params.set('q', query)
      return apiGet<SessionFileList>(`${owner}/files/list?${params.toString()}`, signal)
    },
    enabled: enabled && owner !== null,
    placeholderData: keepPreviousData,
    staleTime: 30_000,
    ...NO_RETRY,
  })
}

/** Git worktree checkpoints and rewind eligibility for a session. */
export function useSessionCheckpoints(id: string, enabled = true) {
  return useQuery({
    queryKey: [...f1Keys.session(id), 'checkpoints'] as const,
    queryFn: ({ signal }) => apiGet<SessionCheckpointsResponse>(`/sessions/${encodeURIComponent(id)}/checkpoints`, signal),
    enabled,
    ...NO_RETRY,
  })
}

export interface RemoteSession {
  id: string
  projectId: string
  projectName: string
  cwd: string
  name: string
  status: 'starting' | 'running' | 'exited' | 'failed'
  url?: string
  startedAt?: string
  endedAt?: string
  error?: string
}

export interface GithubRepo {
  nameWithOwner: string
  name: string
  description?: string
  isPrivate: boolean
  updatedAt: string
  projectId?: string
}

/** Claude Code Remote Control sessions of every project, newest first; no push event, so it polls. */
export function useRemoteSessions() {
  return useQuery({
    queryKey: f1Keys.remoteSessions,
    queryFn: ({ signal }) => apiGet<RemoteSession[]>('/remote-sessions', signal),
    // eslint-disable-next-line no-restricted-syntax -- the daemon has no remote-session SSE event yet
    refetchInterval: (query) => (query.state.data?.some((entry) => entry.status === 'starting') ? 3000 : 15000),
  })
}

/** Repos of the GitHub account (`projectId` set when already a registered project). */
export function useGithubRepos() {
  return useQuery({
    queryKey: f1Keys.githubRepos,
    queryFn: ({ signal }) => apiGet<GithubRepo[]>('/github/repos', signal),
    ...NO_RETRY,
  })
}

const COST_MISSING = [...f1Keys.capabilities, 'cost-missing'] as const

export function markCostMissing(client: QueryClient): void {
  client.setQueryData(COST_MISSING, true)
}

/**
 * Cost of one ticket (T1). The first 404 marks the route missing for the whole app, so the other
 * cards stop asking.
 */
export function useTicketCost(key: string) {
  const client = useQueryClient()
  const missing = useQuery({
    queryKey: COST_MISSING,
    queryFn: () => false,
    enabled: false,
    initialData: false,
  }).data
  return useQuery({
    queryKey: f1Keys.cost(key),
    queryFn: async ({ signal }) => {
      try {
        return await apiGet<TicketCost>(`/tickets/${encodeURIComponent(key)}/cost`, signal)
      } catch (error) {
        if (isMissing(error)) markCostMissing(client)
        throw error
      }
    },
    enabled: !missing,
    ...NO_RETRY,
  })
}

/** Cost of every ticket, keyed by ticket key (`GET /tickets/costs`). */
export type TicketCosts = Record<string, TicketCostSummary>

const COSTS_MISSING = [...f1Keys.capabilities, 'costs-missing'] as const
const NO_COSTS: TicketCosts = {}

/**
 * One request for the whole board instead of one per card. A daemon without the route (404/405)
 * settles once to an empty map: the cards show no cost and nothing else is asked.
 */
export function useTicketCostMap<T>(select: (costs: TicketCosts) => T) {
  const client = useQueryClient()
  const tickets = useTickets().data
  const keysParam = useMemo(() => {
    if (!tickets) return ''
    return tickets
      .filter((ticket) => ticket.status !== 'done' && ticket.status !== 'cancelled')
      .map((ticket) => ticket.key)
      .sort()
      .map((key) => encodeURIComponent(key))
      .join(',')
  }, [tickets])
  const missing = useQuery({
    queryKey: COSTS_MISSING,
    queryFn: () => false,
    enabled: false,
    initialData: false,
  }).data
  return useQuery({
    queryKey: [...f1Keys.costs, keysParam] as const,
    queryFn: async ({ signal }) => {
      try {
        return await apiGet<TicketCosts>(`/tickets/costs?keys=${keysParam}`, signal)
      } catch (error) {
        if (!isMissing(error)) throw error
        client.setQueryData(COSTS_MISSING, true)
        return NO_COSTS
      }
    },
    select,
    enabled: !missing && keysParam.length > 0,
    placeholderData: keepPreviousData,
    ...NO_RETRY,
  })
}

/** The cost of one board card, read from the shared map. */
export function useTicketCosts(key: string): TicketCostSummary | undefined {
  const select = useCallback((costs: TicketCosts) => costs[key], [key])
  return useTicketCostMap(select).data
}

/** False for untouched `todo`/`queued` tickets with no branch or flow, avoiding cold `gh` lookups. */
export function ticketMayHavePr(ticket: Ticket, flow?: FlowRun): boolean {
  if (flow || ticket.flowSummary || ticket.branch) return true
  return ticket.status !== 'todo' && ticket.status !== 'queued'
}

export function useTicketPr(key: string, enabled: boolean) {
  return useQuery({
    queryKey: f1Keys.pr(key),
    queryFn: ({ signal }) => apiGet<TicketPr>(`/tickets/${encodeURIComponent(key)}/pr`, signal),
    enabled,
    ...NO_RETRY,
  })
}

export function useRunDetail(runId: string, enabled: boolean) {
  return useQuery({
    queryKey: f1Keys.run(runId),
    queryFn: ({ signal }) => apiGet<RunDetail>(`/runs/${encodeURIComponent(runId)}`, signal),
    enabled,
    ...NO_RETRY,
  })
}

/** Blocked tickets that count in the inbox: the badge and the page read the same rule. */
export function isBlockedStatus(status: string): boolean {
  return status === 'blocked' || status.startsWith('blocked:')
}

/** Inbox badge: entries waiting for a decision plus blocked issues. */
export function useInboxTotal(): number {
  const entries = useQuery({ ...inboxQuery, select: countInbox }).data
  const blocked = useQuery({
    queryKey: f1Keys.tickets,
    queryFn: ({ signal }) => apiGet<Ticket[]>('/tickets', signal),
    select: (tickets: Ticket[]) => tickets.filter((ticket) => isBlockedStatus(ticket.status)).length,
  }).data
  return (entries ?? 0) + (blocked ?? 0)
}

/** A `409` (config file unreadable) will not change by retrying; a `404` is an older daemon. */
const retryProviders = (failures: number, error: unknown): boolean =>
  !(error instanceof ApiError && error.status === 409) && retryOptional(failures, error)

/** `GET /api/settings/providers`: providers, routing matrix and the default provider. */
export function useProviders() {
  return useQuery({
    queryKey: f2Keys.settings('providers'),
    queryFn: ({ signal }) => apiGet<ProviderSettings>('/settings/providers', signal),
    retry: retryProviders,
  })
}

const LAUNCH_DEFAULTS_KEY = ['sessions', 'launch-defaults'] as const

/** Makes the daemon read the models of `provider` again from their source; the known list stays on a failure. */
export function useRefreshModels(provider: string | undefined) {
  const queryClient = useQueryClient()
  return useMutation({
    retry: false,
    mutationFn: () => apiGet<LaunchDefaults>(`/sessions/launch-defaults?${provider ? `provider=${encodeURIComponent(provider)}&` : ''}refresh=1`),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: LAUNCH_DEFAULTS_KEY }),
    onError: (error) => showToast(`Actualisation des modèles impossible : ${error.message}`),
  })
}

/** The daemon-resolved defaults of a new session; no `provider` asks for the configured default. */
export function useLaunchDefaults(provider: string | undefined) {
  return useQuery({
    queryKey: [...LAUNCH_DEFAULTS_KEY, provider ?? ''] as const,
    queryFn: ({ signal }) => apiGet<LaunchDefaults>(`/sessions/launch-defaults${provider ? `?provider=${encodeURIComponent(provider)}` : ''}`, signal),
    ...NO_RETRY,
  })
}

/** Origins of the sessions a run, a flow or a PR fix starts on its own. */
export const WORKFLOW_ORIGINS: readonly string[] = ['run', 'flow', 'pr-fix']
const ALL_SESSION_ORIGINS = `studio-chat,${WORKFLOW_ORIGINS.join(',')}`
const ALL_SESSIONS_LIMIT = 60
const NO_SESSIONS: SessionInfo[] = []

/** The daemon sessions of these origins: the `limit` (default 30) last active chats, as many workflow sessions of unmerged tickets, and every live one. */
const daemonSessionsQuery = (origins: string, limit?: number) => ({
  queryKey: [...queryKeys.sessions, 'list', origins] as const,
  queryFn: async ({ signal }: { signal: AbortSignal }) => {
    const params = limit ? `origin=${origins}&limit=${limit}` : `origin=${origins}`
    const rows = await apiGet<{ session?: SessionInfo }[]>(`/sessions/unified?${params}`, signal)
    return rows.flatMap((row) => (row.session ? [row.session] : []))
  },
  ...NO_RETRY,
})

/** The conversations started from the studio. */
export function useChatSessions() {
  return useQuery(daemonSessionsQuery('studio-chat'))
}

/** The studio conversations and workflow sessions in one request. */
export function useAllSessions(): SessionInfo[] {
  return useQuery(daemonSessionsQuery(ALL_SESSION_ORIGINS, ALL_SESSIONS_LIMIT)).data ?? NO_SESSIONS
}

export interface WorktreeRow {
  key: string
  project?: string
  path: string
  branch?: string | null
  exists?: boolean
  modified?: boolean
}

/** Active worktrees managed by the daemon (`GET /worktrees`). */
export function useWorktrees() {
  return useQuery({
    queryKey: queryKeys.worktrees,
    queryFn: ({ signal }) => apiGet<WorktreeRow[]>('/worktrees', signal),
    ...NO_RETRY,
  })
}

/** Files, images, links and attachments the session touched, newest first (aggregated by the daemon), refreshed every 10 s while live. */
export function useSessionElements(id: string, live: boolean) {
  return useQuery({
    queryKey: [...f1Keys.session(id), 'elements'] as const,
    queryFn: ({ signal }) => apiGet<SessionElement[]>(`/sessions/${encodeURIComponent(id)}/elements`, signal),
    // eslint-disable-next-line no-restricted-syntax -- the daemon pushes no event when a tool touches a file
    refetchInterval: live ? 10_000 : false,
    ...NO_RETRY,
  })
}

/** The text of one file of a session (`GET /sessions/:id/files/text`); refusals (403, 413, 415) surface as the query error. */
export function useSessionFileText(id: string, path: string, enabled: boolean) {
  return useQuery({
    queryKey: [...f1Keys.session(id), 'file-text', path] as const,
    queryFn: async ({ signal }) => {
      const response = await authFetch(`${apiBase()}/sessions/${encodeURIComponent(id)}/files/text?path=${encodeURIComponent(path)}`, { signal })
      if (!response.ok) throw new ApiError('http', `HTTP ${response.status}`, response.status)
      return response.text()
    },
    enabled,
    ...NO_RETRY,
  })
}

/** The daemon automations (`GET /automations`); an SSE `automation.*` event refreshes them. */
export function useAutomations() {
  return useQuery({
    queryKey: queryKeys.automations,
    queryFn: ({ signal }) => apiGet<Automation[]>('/automations', signal),
    ...NO_RETRY,
  })
}

export const HERMES_CRON_KEY = ['hermes', 'cron'] as const

/** The Hermes scheduled jobs (`GET /hermes/cron`; `PUT /hermes/cron/:id` pauses or resumes). */
export function useHermesCron() {
  return useQuery({
    queryKey: HERMES_CRON_KEY,
    queryFn: ({ signal }) => apiGet<HermesCronJob[]>('/hermes/cron', signal),
    ...NO_RETRY,
  })
}

/** MCP servers, skills and commands the agents of this machine read from `cwd` (`GET /agent-tools`). */
export function useAgentTools(cwd: string | undefined) {
  return useQuery({
    queryKey: queryKeys.agentTools(cwd ?? ''),
    queryFn: ({ signal }) => apiGet<AgentTools>(`/agent-tools?cwd=${encodeURIComponent(cwd ?? '')}`, signal),
    enabled: Boolean(cwd),
    ...NO_RETRY,
  })
}

/** A passage of an automation (`GET /automations/:id/runs`), the fields shown; the daemon generates no type for it. */
export interface AutomationRunLine {
  id: string
  startedAt: string
  status: string
  error?: string
  note?: string
}

/** Under the automations key: an `automation.*` event refreshes it too. */
export function useAutomationRuns(id: string) {
  return useQuery({
    queryKey: [...queryKeys.automations, id, 'runs'] as const,
    queryFn: ({ signal }) => apiGet<AutomationRunLine[]>(`/automations/${encodeURIComponent(id)}/runs`, signal),
    ...NO_RETRY,
  })
}
