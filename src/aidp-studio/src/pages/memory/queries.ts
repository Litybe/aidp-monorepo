import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { apiGet, apiSend, retryOptional } from '../../api/http'
import { f2Keys } from '../../api/f2Keys'
import type { Memory, MemoryKind, MemoryPatch, RagHit, ReindexResult } from '../../api/types/memory'
import { useActiveProjectParam } from '../../components/ProjectSelector'
import { asList } from '../../lib/format'

export interface MemoryFilter {
  status: string
  kind: string
  q: string
}

function queryString(params: Record<string, string | null | undefined>): string {
  const search = new URLSearchParams()
  for (const [key, value] of Object.entries(params)) if (value) search.set(key, value)
  const text = search.toString()
  return text === '' ? '' : `?${text}`
}

/** `GET /api/memory?status=&kind=&q=` (C11, P6). `SSE memory.*` invalidates the `['memory']` family. */
export function useMemories(filter: MemoryFilter) {
  const { project, ready } = useActiveProjectParam()
  return useQuery({
    queryKey: f2Keys.memoryList(filter.status, filter.kind, filter.q, project),
    queryFn: ({ signal }) => apiGet<unknown>(`/memory${queryString({ ...filter, project })}`, signal),
    select: (body) => asList<Memory>(body),
    enabled: ready,
    retry: retryOptional,
  })
}

/** Number of proposals waiting for approval: the sidebar badge. */
export function useProposedCount() {
  const { project, ready } = useActiveProjectParam()
  return useQuery({
    queryKey: f2Keys.memoryProposed(project),
    queryFn: ({ signal }) => apiGet<unknown>(`/memory${queryString({ status: 'proposed', project })}`, signal),
    select: (body) => asList<Memory>(body).length,
    enabled: ready,
    retry: retryOptional,
  })
}

/** `GET /api/rag/search?q=&source=&budget=`; runs only once a query was submitted. */
export function useRagSearch(q: string, source: string) {
  const { project, ready } = useActiveProjectParam()
  return useQuery({
    queryKey: f2Keys.ragSearch(q, source, project),
    queryFn: ({ signal }) => apiGet<unknown>(`/rag/search${queryString({ q, source, project })}`, signal),
    select: (body) => ((body as { hits?: RagHit[] } | null)?.hits ?? []),
    enabled: ready && q.trim() !== '',
    retry: retryOptional,
  })
}

function useMemoryMutation<V>(send: (value: V, project: string | null) => Promise<unknown>) {
  const { project } = useActiveProjectParam()
  const client = useQueryClient()
  return useMutation({
    mutationFn: (value: V) => send(value, project),
    onSuccess: () => client.invalidateQueries({ queryKey: f2Keys.memory }),
  })
}

export const useApprove = () =>
  useMemoryMutation((id: string, project) => apiSend('POST', `/memory/${encodeURIComponent(id)}/approve${queryString({ project })}`))
export const useArchive = () =>
  useMemoryMutation((id: string, project) => apiSend('POST', `/memory/${encodeURIComponent(id)}/archive${queryString({ project })}`))
export const useMerge = () =>
  useMemoryMutation(({ id, into }: { id: string; into: string }, project) =>
    apiSend('POST', `/memory/${encodeURIComponent(id)}/merge${queryString({ project })}`, { into }),
  )
export const useEditMemory = () =>
  useMemoryMutation(({ id, patch }: { id: string; patch: MemoryPatch }, project) =>
    apiSend('PATCH', `/memory/${encodeURIComponent(id)}${queryString({ project })}`, patch),
  )

/** `POST /api/rag/reindex`. */
export function useReindex() {
  const { project } = useActiveProjectParam()
  return useMutation({ mutationFn: () => apiSend<ReindexResult | undefined>('POST', `/rag/reindex${queryString({ project })}`) })
}

/** `path:L12-30`, from `lines` as `[12, 30]` or `"12-30"`; the bare path when there is none. */
export function citation(hit: Pick<RagHit, 'path' | 'lines'>): string {
  const { lines } = hit
  if (Array.isArray(lines)) return `${hit.path}:L${lines[0]}-${lines[1]}`
  if (typeof lines === 'string' && lines !== '') return `${hit.path}:L${lines.replace(/^L/, '')}`
  return hit.path
}

export const KIND_LABEL: Record<MemoryKind, string> = {
  decision: 'décision',
  convention: 'convention',
  lesson: 'leçon',
  gotcha: 'piège',
  preference: 'préférence',
  fact: 'fait',
  incident: 'incident',
}

export const STATUS_LABEL: Record<string, string> = {
  proposed: 'proposée',
  active: 'active',
  stale: 'périmée',
  archived: 'archivée',
  superseded: 'remplacée',
}
