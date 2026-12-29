import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import type { McpHubView } from './generated/McpHubView'
import type { McpWorkflowRow } from './generated/McpWorkflowRow'
import type { McpWorkflowsView } from './generated/McpWorkflowsView'
import { apiGet, apiSend } from './http'
import { queryKeys } from './queries'

export type McpTransport = 'stdio' | 'http'

/** A server of `.mcp.json`; secret values never come back, only their key names. */
export interface McpServer {
  name: string
  transport: McpTransport
  command?: string
  args?: string[]
  url?: string
  envKeys: string[]
  headerKeys: string[]
  enabled: boolean
  source: string
}

/** Body of a create or update; an empty secret value keeps the stored value of that key. */
export interface McpServerInput {
  transport?: McpTransport
  command?: string
  args?: string[]
  url?: string
  env?: Record<string, string>
  headers?: Record<string, string>
  enabled?: boolean
}

const mcpServersKey = (projectId?: string) => ['mcp', 'servers', projectId ?? null] as const
const query = (projectId?: string) => (projectId ? `?project_id=${encodeURIComponent(projectId)}` : '')
const serverPath = (name: string, projectId?: string) => `/mcp/servers/${encodeURIComponent(name)}${query(projectId)}`

export function useMcpServers(projectId?: string) {
  return useQuery({
    queryKey: mcpServersKey(projectId),
    queryFn: ({ signal }) => apiGet<McpServer[]>(`/mcp/servers${query(projectId)}`, signal),
    retry: false,
  })
}

export function useSaveMcpServer(projectId?: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ name, input }: { name: string; input: McpServerInput }) => apiSend<McpServer>('PUT', serverPath(name, projectId), input),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: mcpServersKey(projectId) }),
  })
}

export function useDeleteMcpServer(projectId?: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (name: string) => apiSend<unknown>('DELETE', serverPath(name, projectId)),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: mcpServersKey(projectId) }),
  })
}

const hubDefaultsKey = ['mcp', 'hub'] as const
const workflowsKey = ['mcp', 'hub', 'workflows'] as const
const sessionMcpPath = (id: string) => `/sessions/${encodeURIComponent(id)}/mcp`

/** The hub servers and their switches by default. */
export function useMcpHubDefaults() {
  return useQuery({ queryKey: hubDefaultsKey, queryFn: ({ signal }) => apiGet<McpHubView>('/mcp-hub', signal), retry: false })
}

export function useSaveMcpHubDefaults() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (enabled: string[]) => apiSend<McpHubView>('PUT', '/mcp-hub', { enabled }),
    onSuccess: (view) => queryClient.setQueryData(hubDefaultsKey, view),
  })
}

/** The switches of one session; a `session.mcp` event refreshes them when the agent turns a server on. */
export function useSessionMcp(id: string) {
  return useQuery({
    queryKey: [...queryKeys.sessions, 'mcp', id],
    queryFn: ({ signal }) => apiGet<McpHubView>(sessionMcpPath(id), signal),
    retry: false,
  })
}

/** Turning on adds one server (`POST`), so an activation by the agent in between is not lost. */
export function useToggleSessionMcp(id: string) {
  const queryClient = useQueryClient()
  const queryKey = [...queryKeys.sessions, 'mcp', id]
  return useMutation({
    mutationFn: ({ server, on, view }: { server: string; on: boolean; view: McpHubView }) =>
      on
        ? apiSend<McpHubView>('POST', sessionMcpPath(id), { server })
        : apiSend<McpHubView>('PUT', sessionMcpPath(id), { enabled: view.servers.filter((entry) => entry.active && entry.name !== server).map((entry) => entry.name) }),
    onMutate: () => queryClient.cancelQueries({ queryKey }),
    onSuccess: (view) => queryClient.setQueryData(queryKey, view),
    onError: () => queryClient.invalidateQueries({ queryKey }),
  })
}

export function useMcpWorkflows() {
  return useQuery({ queryKey: workflowsKey, queryFn: ({ signal }) => apiGet<McpWorkflowsView>('/mcp-hub/workflows', signal), retry: false })
}

/** `null` gives the workflow back its rules and its `mcp:`. */
export function useSaveMcpWorkflow() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ row, enabled }: { row: McpWorkflowRow; enabled: string[] | null }) =>
      apiSend<McpWorkflowRow>('PUT', `/mcp-hub/workflows/${row.kind}/${encodeURIComponent(row.id)}`, { enabled }),
    onSuccess: (saved) =>
      queryClient.setQueryData<McpWorkflowsView>(workflowsKey, (view) =>
        view && { workflows: view.workflows.map((row) => (row.kind === saved.kind && row.id === saved.id ? saved : row)) },
      ),
  })
}
