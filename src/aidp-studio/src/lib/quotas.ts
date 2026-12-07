import { formatCountdown, toResetMs } from './gauge'

export interface QuotaWindow {
  id: string
  label: string
  window: string
  remainingFraction: number | null
  resetAt: string | null
}

export interface ProviderQuota {
  provider: string
  runner: string
  groups: { name: string; windows: QuotaWindow[] }[]
  usage: { period: string; requests: number; tokens: number; resetAt?: string | null; requestCap: number | null; tokenCap: number | null } | null
  error: string | null
  fetchedAt: string
}

export interface ProviderQuotas {
  providers: ProviderQuota[]
  subscriptions: SubscriptionQuota[]
}

/** Level of a subscription window, as the daemon computes it. */
export type UsageLevel = 'ok' | 'warn' | 'critical'

export interface SubscriptionWindow {
  label: string
  window: string
  usedPercent: number
  remainingFraction: number
  resetsAt: string | null
  level: UsageLevel
}

/** One plan aggregated by the daemon (`claude`, `antigravity`). */
export interface SubscriptionQuota {
  subscription: string
  fiveHour: SubscriptionWindow | null
  weekly: SubscriptionWindow | null
  error: string | null
}

/** Lowest remaining fraction over every window of a provider; null when none is known. */
export function minRemaining(quota: ProviderQuota | undefined): number | null {
  const values = (quota?.groups ?? []).flatMap((group) => group.windows).map((window) => window.remainingFraction).filter((value): value is number => value !== null && Number.isFinite(value))
  return values.length === 0 ? null : Math.min(...values)
}

export function percentLabel(fraction: number): string {
  return `${Math.round(Math.min(1, Math.max(0, fraction)) * 100)} %`
}

/** `reset dans 3 h 05`, or `reset inconnu` / `réinitialisé`. */
export function resetIn(resetAt: string | null, nowMs: number): string {
  const ms = toResetMs(resetAt)
  if (ms === null) return 'reset inconnu'
  return ms <= nowMs ? 'réinitialisé' : `reset dans ${formatCountdown(ms - nowMs)}`
}

const COUNT = new Intl.NumberFormat('fr-FR')

function compact(value: number): string {
  if (value >= 1e6) return `${COUNT.format(Math.round(value / 1e5) / 10)} M`
  if (value >= 1e3) return `${COUNT.format(Math.round(value / 100) / 10)} k`
  return COUNT.format(value)
}

/** `152 req · 104 M tokens ce mois`, with `/ cap` when a cap exists. */
export function usageLabel(usage: NonNullable<ProviderQuota['usage']>): string {
  const req = `${COUNT.format(usage.requests)}${usage.requestCap ? ` / ${COUNT.format(usage.requestCap)}` : ''} req`
  const tok = `${compact(usage.tokens)}${usage.tokenCap ? ` / ${compact(usage.tokenCap)}` : ''} tokens`
  return `${req} · ${tok} ce mois`
}
