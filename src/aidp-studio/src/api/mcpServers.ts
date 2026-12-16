import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { apiGet } from './client'
import { apiSend } from './send'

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
