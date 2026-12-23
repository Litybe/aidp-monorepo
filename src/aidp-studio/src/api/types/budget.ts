// Budget page: C6/C7 of gamedev-contracts.md, T1 to T6 of PLAN-GAMEDEV.md section 6.

import type { BudgetSettings } from '../generated/BudgetSettings'
import type { NightSettings } from '../generated/NightSettings'
import type { PerTicketBudget } from '../generated/PerTicketBudget'
export type { BudgetSettings } from '../generated/BudgetSettings'
export type { NightSettings } from '../generated/NightSettings'
export type { PerTicketBudget } from '../generated/PerTicketBudget'
export type { UsageBucket } from '../generated/UsageBucket'
export type { UsageResponse } from '../generated/UsageResponse'

export const ROUTES = ['code', 'art', 'map', 'doc', 'audio'] as const
export type Route = (typeof ROUTES)[number]

export type UsageGroupBy = 'day' | 'route' | 'stage' | 'model' | 'ticket'

/** `GET /api/pixellab/balance`: the last known balance (raw `get_balance` answer) and when it was seen. */
export interface PixellabBalance {
  balance: Record<string, unknown> | number | null
  recordedAt?: string | null
  minReserve?: number | null
}

/** One item of `GET /api/cost/anomalies` (array, or `{ items }`). */
export interface CostAnomaly {
  kind?: string
  ticketKey?: string
  message: string
  at?: string
}

/** Body of `PUT /api/settings/budget`: any subset of the keys; `stop_at_7d_percent: null` clears the stop. */
export interface BudgetUpdate {
  budget?: {
    per_ticket?: Partial<PerTicketBudget>
    pixellab?: Partial<BudgetSettings['budget']['pixellab']>
  }
  dispatcher?: { slots?: number; test_slots?: number; bug_slots?: number; stop_at_7d_percent?: number | null; night?: Partial<NightSettings> }
}

/** Reply flags of every `PUT /api/settings/*`; the rest of the reply has the shape of the `GET`. */
export interface SaveFlags {
  /** A daemon restart is needed for the change to apply (never, today: the files are reread). */
  reloadRequired: boolean
  /** `false` when the body changed nothing and the file was left alone. */
  changed: boolean
}
