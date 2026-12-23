// C10 of gamedev-contracts.md: memory object and RAG search.

import type { Memory } from '../generated/Memory'
import type { MemoryKind } from '../generated/MemoryKind'
import type { MemoryStatus } from '../generated/MemoryStatus'
export type { Memory } from '../generated/Memory'
export type { MemoryKind } from '../generated/MemoryKind'
export type { MemoryRef } from '../generated/MemoryRef'
export type { MemoryStatus } from '../generated/MemoryStatus'

export const MEMORY_KINDS = ['decision', 'convention', 'lesson', 'gotcha', 'preference', 'fact', 'incident'] as const satisfies readonly MemoryKind[]
export const MEMORY_STATUSES = ['proposed', 'active', 'stale', 'archived', 'superseded'] as const satisfies readonly MemoryStatus[]

/** `PATCH /api/memory/:id`. */
export type MemoryPatch = Partial<Pick<Memory, 'title' | 'text' | 'kind' | 'scope'>>

/** One entry of `hits` in the `GET /api/rag/search` body `{project, query, usedTokens, budgetTokens, dropped, hits}`. */
export interface RagHit {
  id: string
  source: string
  path: string
  /** `[start, end]`, or a string like `12-30`. */
  lines?: [number, number] | string
  score: number
  text: string
}

export interface ReindexResult {
  indexed?: number
  updated?: number
  removed?: number
  durationMs?: number
}
