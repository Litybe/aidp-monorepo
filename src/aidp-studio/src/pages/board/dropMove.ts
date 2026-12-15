import type { ColumnId } from '../../api/types'

/** The daemon call that moves a ticket to a board column. */
export interface DropMove {
  route: 'status' | 'force'
  body: Record<string, unknown>
}

const REASON = 'déplacé par glisser-déposer'

/**
 * What a drop on `column` asks the daemon. Plain statuses go through `POST /tickets/:key/status` (forced, with the
 * `phase` for the test columns); review and merge rest on labels the status route does not set, so they use
 * `POST /tickets/:key/force`, which also skips the steps before.
 */
export function dropMove(column: ColumnId): DropMove {
  switch (column) {
    case 'triage':
      return { route: 'status', body: { status: 'blocked', reason: 'needs-refine', force: true } }
    case 'ready':
      return { route: 'status', body: { status: 'todo', reason: REASON, force: true } }
    case 'queued':
      return { route: 'status', body: { status: 'queued', reason: REASON, force: true } }
    case 'realisation':
      return { route: 'status', body: { status: 'in-progress', phase: 'dev', reason: REASON, force: true } }
    case 'review':
      return { route: 'force', body: { target: 'review', reason: REASON } }
    case 'to-test':
      return { route: 'status', body: { status: 'in-progress', phase: 'to-test', reason: REASON, force: true } }
    case 'test':
      return { route: 'status', body: { status: 'in-progress', phase: 'testing', reason: REASON, force: true } }
    case 'merge':
      return { route: 'force', body: { target: 'merge', reason: REASON } }
    case 'blocked':
      return { route: 'status', body: { status: 'blocked', reason: REASON, force: true } }
  }
}

export const DRAG_TYPE = 'application/x-aidp-ticket'
