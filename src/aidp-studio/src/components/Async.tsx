import type { UseQueryResult } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import { isMissing, isUnsupported } from '../api/http'
import { ComingSoon } from './ComingSoon'
import { Skeleton } from './ui/Skeleton'

interface AsyncProps<T> {
  query: UseQueryResult<T, unknown>
  /** Names the feature in the « bientôt disponible » line. */
  what: string
  /** Also treat `400` as missing (a `groupBy` value the daemon does not know yet). */
  soft400?: boolean
  children: (data: T) => ReactNode
}

function formatAsyncError(error: unknown): string {
  if (!(error instanceof Error)) return 'erreur'
  if (error.message.includes('several projects registered')) {
    return 'plusieurs projets enregistrés : sélectionnez un projet actif.'
  }
  return error.message
}

/** Loading, error and « not served yet » states of one query; the page keeps rendering around it. */
export function Async<T>({ query, what, soft400 = false, children }: AsyncProps<T>) {
  if (query.isError) {
    if (soft400 ? isUnsupported(query.error) : isMissing(query.error)) return <ComingSoon what={what} />
    return (
      <p className="text-xs text-err" role="alert">
        {what} : {formatAsyncError(query.error)}
      </p>
    )
  }
  if (query.data === undefined) return <Skeleton label={`${what} : chargement…`} />
  return <>{children(query.data)}</>
}
