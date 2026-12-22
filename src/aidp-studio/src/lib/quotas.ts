import type { SubscriptionQuota } from '../api/generated/SubscriptionQuota'
import type { UsageLevel } from '../api/generated/UsageLevel'
import { formatDuration } from './format'
import { toResetMs } from './gauge'

export interface QuotaWindow {
  id: string
  label: string
  window: string
  remainingFraction: number | null
  level: UsageLevel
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

/** Highest used fraction over every window of a provider; null when none is known. */
export function maxUsed(quota: ProviderQuota | undefined): number | null {
  const values = (quota?.groups ?? []).flatMap((group) => group.windows).map((window) => window.remainingFraction).filter((value): value is number => value !== null && Number.isFinite(value))
  return values.length === 0 ? null : 1 - Math.min(...values)
}

export function percentLabel(fraction: number): string {
  return `${Math.round(Math.min(1, Math.max(0, fraction)) * 100)} %`
}

/** `reset dans 3 h 05`, or `reset inconnu` / `réinitialisé`. */
export function resetIn(resetAt: string | null, nowMs: number): string {
  const ms = toResetMs(resetAt)
  if (ms === null) return 'reset inconnu'
  return ms <= nowMs ? 'réinitialisé' : `reset dans ${formatDuration(ms - nowMs)}`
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

export type QuotaLevel = 'ok' | 'warn' | 'danger' | 'unknown'

/** One cheerful colour per provider, mid-tone so it reads on the dark and the light theme. */
const PROVIDER_COLORS: Record<string, string> = {
  claude: '#e8895a',
  anthropic: '#e8895a',
  antigravity: '#4fa3e8',
  gemini: '#7b8cf0',
  hermes: '#e0709f',
  free: '#4fb98a',
  openai: '#3fb5a3',
}
const FALLBACK_COLOR = '#5bb0d6'
const WARN_COLOR = 'var(--color-warn)'
const DANGER_COLOR = 'var(--color-err)'

export function providerColor(provider: string): string {
  const key = provider.toLowerCase()
  const found = Object.keys(PROVIDER_COLORS).find((name) => key === name || key.startsWith(`${name}-`) || key.startsWith(`${name}:`))
  return found ? PROVIDER_COLORS[found]! : FALLBACK_COLOR
}

/** Bar fill: the provider colour while all is well, amber then red as the quota is used up. */
export function quotaFill(provider: string, level: QuotaLevel): string {
  if (level === 'danger') return DANGER_COLOR
  if (level === 'warn') return WARN_COLOR
  return level === 'unknown' ? 'var(--color-line-strong)' : providerColor(provider)
}
