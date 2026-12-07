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
}

/** Providers a new session may use; other `hermes-*` profiles (ro/ed/art) are flow-only. */
export const SESSION_PROVIDERS = new Set(['auto', 'claude', 'agy', 'free', 'gemini', 'hermes', 'hermes-agy', 'hermes-claude', 'hermes-free'])

const isAntigravity = (quota: ProviderQuota) => quota.runner === 'antigravity' || quota.groups.some((group) => /antigravity/i.test(group.name))
const isFree = (quota: ProviderQuota) => quota.provider.toLowerCase().includes('free')

/**
 * Quotas of the subscriptions only (Claude has its own gauges): every Antigravity entry merged into one with the
 * tightest window per kind (`5h`, `weekly`), then Free LLM. Window names differ per provider (`5h`, `Gemini (5h)`): match by substring.
 */
export function subscriptionQuotas(quotas: ProviderQuota[]): ProviderQuota[] {
  const agy = quotas.filter(isAntigravity)
  const tightest = new Map<string, QuotaWindow>()
  for (const window of agy.flatMap((quota) => quota.groups.flatMap((group) => group.windows))) {
    const kind = /5\s?h/i.test(window.window) ? '5h' : 'weekly'
    const best = tightest.get(kind)
    if (!best || (window.remainingFraction ?? Infinity) < (best.remainingFraction ?? Infinity)) tightest.set(kind, window)
  }
  const out: ProviderQuota[] = []
  const [first] = agy
  if (first) {
    const windows = [...tightest.entries()].map(([kind, window]) => ({ ...window, window: kind }))
    out.push({ ...first, provider: 'antigravity', groups: windows.length > 0 ? [{ name: 'Antigravity', windows }] : [], usage: null, error: windows.length > 0 ? null : (agy.find((quota) => quota.error)?.error ?? null) })
  }
  const free = quotas.filter((quota) => isFree(quota) && !isAntigravity(quota))
  const freeQuota = free.find((quota) => minRemaining(quota) !== null || quota.usage) ?? free[0]
  if (freeQuota) out.push(freeQuota)
  return out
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
