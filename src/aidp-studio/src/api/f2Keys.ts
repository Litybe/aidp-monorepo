/** Query keys of the F2 pages. Prefixes let one SSE event invalidate a whole family. */
export const f2Keys = {
  unity: ['unity'] as const,
  unityStatus: (project: string | null = null) => ['unity', 'status', project ?? ''] as const,
  usageBy: (groupBy: string, from?: string) => ['usage', groupBy, from ?? ''] as const,
  budgetAnomalies: ['budget', 'anomalies'] as const,
  pixellab: ['budget', 'pixellab'] as const,
  settingsAll: ['settings'] as const,
  settings: (name: string) => ['settings', name] as const,
  catalog: (name: string) => ['catalog', name] as const,
  dispatcherSlots: ['dispatcher', 'slots'] as const,
  memory: ['memory'] as const,
  memoryList: (status: string, kind: string, q: string, project: string | null = null) => ['memory', 'list', status, kind, q, project ?? ''] as const,
  memoryModel: ['memory-model'] as const,
  memoryProposed: (project: string | null = null) => ['memory', 'proposed', project ?? ''] as const,
  ragSearch: (q: string, source: string, project: string | null = null) => ['rag', q, source, project ?? ''] as const,
  artTickets: ['tickets', 'art'] as const,
  artFiles: (ticketKey: string) => ['runs', 'art-files', ticketKey] as const,
}
