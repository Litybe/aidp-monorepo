// Art gallery: tickets, flows and `GET /api/runs/:id/files` (C11, F1 daemon).

import type { ArtAssetRun } from '../generated/ArtAssetRun'
import type { RunFile } from '../generated/RunFile'
export type { ArtAssetImage } from '../generated/ArtAssetImage'
export type { ArtAssetRun } from '../generated/ArtAssetRun'
export type { RunFile } from '../generated/RunFile'
export type { RunFileKind } from '../generated/RunFileKind'

/** The part of a ticket of `GET /api/tickets` the gallery needs. */
export interface ArtTicket {
  key: string
  title?: string
  route?: string
  githubNumber?: number
  flowSummary?: { flowKey: string; status?: string } | null
}

/** The part of `GET /api/flows/:key` the gallery needs: effect id to native run id. */
export interface FlowSessions {
  sessions?: Record<string, string>
}

export interface ArtImage {
  runId: string
  file: RunFile
}

export interface ArtAssetsPage {
  runs: ArtAssetRun[]
  /** Cursor (`before`) of the next page, `null` on the last one. */
  next: string | null
}
