// Merge overview: the PR files and diffs (`GET /api/prs/files`, `/api/prs/file-diff`).

export type { PrFileEntry } from '../generated/PrFileEntry'
export type { PrFilesPage } from '../generated/PrFilesPage'

/** `GET /api/prs/file-diff?repo=&number=&path=`. */
export interface PrFileDiff {
  path: string
  diff: string
}
