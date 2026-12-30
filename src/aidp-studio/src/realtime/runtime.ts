import type { QueryClient, QueryKey } from '@tanstack/react-query'
import { fetchEventToken, onTokenChange } from '../api/auth'
import { f2Keys } from '../api/f2Keys'
import { apiGet } from '../api/http'
import { queryKeys } from '../api/queries'
import type { GatewayStatus } from '../api/types'
import { isMemoryModel, MEMORY_MODEL_EVENT } from '../api/types/memoryModel'
import { Ticker } from '../lib/ticker'
import { reloadIfStale } from '../lib/buildVersion'
import { electNotifier, notifyFromEvent, suppressNotificationBurst } from '../lib/notifications'
import { clearPersistedQueryCache } from '../lib/queryPersist'
import { documentVisibility, type VisibilitySource } from '../lib/visibility'
import { EventStream } from './events'
import { InvalidationBatcher, keysForEvent } from './invalidation'

/** The realtime services of the app: created once, outside React, never re-rendering the tree. */
export interface Realtime {
  stream: EventStream
  ticker: Ticker
  batcher: InvalidationBatcher
}

/** The empty key prefixes every query: a resync invalidates the whole cache, through the batcher. */
const EVERY_QUERY: QueryKey = []

export function createRealtime(queryClient: QueryClient, visibility: VisibilitySource = documentVisibility): Realtime {
  const batcher = new InvalidationBatcher((keys) => {
    for (const queryKey of keys) void queryClient.invalidateQueries({ queryKey })
  }, visibility)
  const keepWhenHidden = electNotifier(() => stream.retryNow())
  const stream: EventStream = new EventStream({
    keepWhenHidden,
    probe: async (signal) => {
      const status = await apiGet<GatewayStatus>('/gateway/status', signal)
      queryClient.setQueryData(queryKeys.gatewayStatus, status)
      return status
    },
    onEvent: (event) => {
      notifyFromEvent(event)
      if (event.type === MEMORY_MODEL_EVENT) {
        if (isMemoryModel(event.data)) queryClient.setQueryData(f2Keys.memoryModel, event.data)
        else batcher.add([f2Keys.memoryModel])
        return
      }
      batcher.add(keysForEvent(event))
    },
    onResync: () => batcher.add([EVERY_QUERY]),
    onOpen: () => {
      void reloadIfStale()
      suppressNotificationBurst()
      const failed = queryClient
        .getQueryCache()
        .findAll({ predicate: (query) => query.state.status === 'error' })
        .map((query) => query.queryKey)
      batcher.add(failed)
    },
    getStreamToken: fetchEventToken,
    visibility,
  })
  onTokenChange(() => {
    clearPersistedQueryCache()
    queryClient.clear()
    stream.retryNow(true)
  })
  return { stream, batcher, ticker: new Ticker(visibility) }
}
