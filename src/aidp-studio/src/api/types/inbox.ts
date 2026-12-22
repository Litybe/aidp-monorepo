// What the Inbox page derives from `GET /api/inbox` and `GET /api/tickets`.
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

export interface ModelUpdatePrice {
  input: number
  output: number
}

export interface ModelUpdateChange {
  old: string
  new: string
  provider: string
  oldPrice?: ModelUpdatePrice | null
  newPrice?: ModelUpdatePrice | null
  releaseDate?: string | null
}

export interface ModelUpdateCodename {
  id: string
  series: string
  provider: string
  price?: ModelUpdatePrice | null
  releaseDate?: string | null
  replaceable: string[]
}

export type ModelUpdateStatus = 'pending' | 'applying' | 'applied' | 'ignored' | 'failed'

export interface ModelUpdateProposal {
  id: string
  createdAt: string
  updatedAt: string
  status: ModelUpdateStatus
  message?: string | null
  changes: ModelUpdateChange[]
  codenames: ModelUpdateCodename[]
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
