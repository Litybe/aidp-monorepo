import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { apiGet } from '../../api/client'
import type { SessionSearchResponse } from '../../api/generated/SessionSearchResponse'
import { buildSearchQueryString, type SearchFilters } from './searchModel'

export const searchKeys = {
  all: ['session-search'] as const,
  query: (qs: string) => ['session-search', qs] as const,
}

export function useSessionSearch(filters: SearchFilters) {
  const qs = buildSearchQueryString(filters)
  return useQuery({
    queryKey: searchKeys.query(qs),
    queryFn: ({ signal }) => apiGet<SessionSearchResponse>(`/sessions/search?${qs}`, signal),
    placeholderData: keepPreviousData,
    retry: false,
  })
}
