// `GET`/`PUT /api/settings/providers`, `POST .../route-preview`, `DELETE .../<id>/cooldown` (gateway daemon).
// `routing.when` keys are the daemon's snake_case ones.

import type { ProviderKind } from '../generated/ProviderKind'
import type { ProviderRouting } from '../generated/ProviderRouting'
import type { RuleWhen } from '../generated/RuleWhen'
export type { EnvFromView } from '../generated/EnvFromView'
export type { ProviderEnvView } from '../generated/ProviderEnvView'
export type { ProviderKind } from '../generated/ProviderKind'
export type { ProviderRouting } from '../generated/ProviderRouting'
export type { ProviderSettings } from '../generated/ProviderSettings'
export type { ProviderView } from '../generated/ProviderView'
export type { RoutingRuleView } from '../generated/RoutingRuleView'
export type { RuleWhen } from '../generated/RuleWhen'

export const PROVIDER_KINDS = ['stage', 'session', 'delegation'] as const satisfies readonly ProviderKind[]
export const PROVIDER_ROLES = ['analyzer', 'planner', 'executor', 'reviewer'] as const

export type EnvPut = { name: string; value: string } | { name: string; keep: true }

export interface ProviderPut {
  id: string
  runner: string | null
  program: string | null
  /** Left out away from the daemon PC: the stored arguments are kept. */
  args?: string[]
  models: Record<string, string>
  env: EnvPut[]
  envFrom: { name: string; source: string }[]
}

/** `null` puts a limit back to its default. */
type Clearable<T> = { [K in keyof T]?: T[K] | null }
export type RuleWhenPut = Omit<RuleWhen, 'min_prompt_chars' | 'max_prompt_chars'> & Clearable<Pick<RuleWhen, 'min_prompt_chars' | 'max_prompt_chars'>>

export interface ProviderRoutingPut extends Clearable<Pick<ProviderRouting, 'maxUtilization' | 'cooldownMinutes'>> {
  default: string[]
  rules: { name: string; when: RuleWhenPut; use: string[] }[]
}

export interface ProviderSettingsPut {
  default: string | null
  providers: ProviderPut[]
  routing: ProviderRoutingPut
}

export interface RoutePreviewRequest {
  model: string
  role?: string
  kind?: string
  template?: string
  stage?: string
  prompt?: string
}

export interface RoutePreview {
  rule: string | null
  chain: string[]
  availability: { provider: string; available: boolean; reason?: string }[]
  chosen: string | null
  noneAvailable: boolean
}
