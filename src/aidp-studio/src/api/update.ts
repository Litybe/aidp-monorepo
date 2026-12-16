import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { apiPost } from './actions'
import { apiGet } from './client'
import type { UpdateStatus } from './generated/UpdateStatus'
import type { UpdateWhen } from './generated/UpdateWhen'

const SLOW_POLL_MS = 10 * 60 * 1000
const FAST_POLL_MS = 5000
const KEY = ['update'] as const

/** `GET /api/update`: checked on mount and every 10 minutes, every 5 s while a download or an install runs. */
export function useUpdateStatus() {
  return useQuery({
    queryKey: KEY,
    queryFn: ({ signal }) => apiGet<UpdateStatus>('/update', signal),
    // eslint-disable-next-line no-restricted-syntax -- the daemon pushes no update event: it only knows after a release check
    refetchInterval: (query) => {
      const state = query.state.data?.state
      return state === 'downloading' || state === 'pending' || state === 'applying' ? FAST_POLL_MS : SLOW_POLL_MS
    },
    retry: false,
  })
}

/** `POST /api/update/apply {when}`: the daemon writes the install request, the launcher performs it. */
export function useInstallUpdate() {
  const client = useQueryClient()
  return useMutation({
    mutationFn: (when: UpdateWhen) => apiPost<UpdateStatus>('/update/apply', { when }),
    onSuccess: (status) => client.setQueryData(KEY, status),
  })
}

/** `POST /api/update/download`: asks the daemon to check and download again. */
export function useRetryUpdateDownload() {
  const client = useQueryClient()
  return useMutation({
    mutationFn: () => apiPost<UpdateStatus>('/update/download'),
    onSuccess: (status) => client.setQueryData(KEY, status),
  })
}
