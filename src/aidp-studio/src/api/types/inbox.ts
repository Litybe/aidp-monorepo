// What the Inbox page derives from `GET /api/inbox` and `GET /api/tickets`.

export type { ModelUpdateChange } from '../generated/ModelUpdateChange'
export type { ModelUpdateCodename } from '../generated/ModelUpdateCodename'
export type { ModelUpdatePrice } from '../generated/ModelUpdatePrice'
export type { ModelUpdateProposal } from '../generated/ModelUpdateProposal'
export type { ModelUpdateStatus } from '../generated/ModelUpdateStatus'

import type { InboxEntry } from '../types'
import type { Ticket } from './tickets'

/** A `flow.human` entry, parsed: `detail` reads `<ticket key> / <step id>`. */
export interface FlowDecision {
  entry: InboxEntry
  key: string
  stepId: string
  /** The inbox item id (`fingerprint`). */
  itemId: string | null
}

export interface InboxGroups {
  merges: FlowDecision[]
  budget: FlowDecision[]
  decisions: FlowDecision[]
  questions: InboxEntry[]
  modelUpdates: InboxEntry[]
  others: InboxEntry[]
  blocked: Ticket[]
}
