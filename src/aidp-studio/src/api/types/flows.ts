// A flow run as `GET /api/flows/:key` serves it: the serialized `FlowState` (snake_case) plus
// `repo`, `inbox`, `sessions` and `pr`.

import type { FlowStatus } from '../generated/FlowStatus'
import type { StepState } from '../generated/StepState'
export type { FlowStatus } from '../generated/FlowStatus'
export type { JournalLine } from '../generated/JournalLine'
export type { StepState } from '../generated/StepState'
export type { StepStatus } from '../generated/StepStatus'

export interface StepDef {
  id: string
  kind?: string
  phase?: string | null
  prompt?: string | null
  choices?: string[]
  body?: StepDef[]
}

export interface FlowInboxItem {
  id: string
  step: string
  iteration: number
  prompt?: string | null
  choices?: string[]
  created_at: string
  resolved_at?: string | null
  session_id?: string | null
  context?: GateContextData | null
}

/** Why a gate waits and what it fixes; every field is optional and may be a string, a list or objects. */
export interface GateContextData {
  from_step?: string
  verdict?: string
  spec_issues?: unknown
  blocked_reason?: string | null
  escalations?: { id?: string; decision?: string; reason?: string; stage?: string }[]
  findings?: unknown
  summary?: string | null
  follow_ups?: unknown
}

export interface FlowRun {
  key: string
  def: { id: string; version: number; steps: StepDef[] }
  status: FlowStatus
  current?: string | null
  steps: Record<string, StepState>
  started_at?: string | null
  ended_at?: string | null
  repo?: string
  inbox?: FlowInboxItem[]
  /** Effect id `<step>:<iteration>:start_pipeline` to native run id or session id. */
  sessions?: Record<string, string>
  pr?: { number: number; url?: string | null; repository?: string | null } | null
}

