// `GET`/`PUT /api/settings/providers`, `POST .../route-preview`, `DELETE .../<id>/cooldown` (gateway daemon).
// `routing.when` keys are the daemon's snake_case ones.

export const PROVIDER_KINDS = ['stage', 'session', 'delegation'] as const
export type ProviderKind = (typeof PROVIDER_KINDS)[number]

export const PROVIDER_ROLES = ['analyzer', 'planner', 'executor', 'reviewer'] as const

export interface ProviderEnvView {
  name: string
  secret: boolean
  /** A secret has a stored value (never returned: `value` is null). */
  set: boolean
  value: string | null
}

/** A child variable read from a variable of the daemon's environment: names only, never a value. */
export interface EnvFromView {
  name: string
  source: string
  /** The daemon's environment holds the source variable; absent away from the daemon PC. */
  defined?: boolean
}

export interface ProviderView {
  id: string
  builtin: boolean
  runner: string | null
  program: string | null
  args: string[]
  /** Tier to model name; a tier without entry is not mapped. */
  models: Record<string, string>
  env: ProviderEnvView[]
  envFrom: EnvFromView[]
  /** `refuse` (default) or `allow`: what a launch with restrictions the runner cannot enforce does. */
  unenforcedRules: string
  onSubscription: boolean
  found: boolean
  /** Offered when starting a session or a terminal. */
  sessionPickable: boolean
  version: string | null
  cooldownUntil: string | null
  unavailableReason: string | null
}

/** Conditions of a rule; a key absent from the body is a condition not set. */
export interface RuleWhen {
  roles?: string[]
  tiers?: string[]
  kinds?: string[]
  templates?: string[]
  stages?: string[]
  keywords?: string[]
  min_prompt_chars?: number | null
  max_prompt_chars?: number | null
}

export interface RoutingRuleView {
  name: string
  when: RuleWhen
  use: string[]
}

export interface ProviderRouting {
  default: string[]
  rules: RoutingRuleView[]
  maxUtilization: number | null
  cooldownMinutes: number | null
}

export interface ProviderSettings {
  /** `null` is claude, `"auto"` lets the routing matrix choose. */
  default: string | null
  tiers: string[]
  runners: string[]
  providers: ProviderView[]
  routing: ProviderRouting
  /** True from the daemon PC only: secrets, programs, arguments and environment are read-only elsewhere. */
  secretsWritable: boolean
}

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

export interface ProviderSettingsPut {
  default: string | null
  providers: ProviderPut[]
  routing: ProviderRouting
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
