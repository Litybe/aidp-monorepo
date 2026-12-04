import { memo } from 'react'
import { useDispatcherBudget, useLastRateLimit, useProviderQuotas } from '../api/queries'
import type { DispatcherBudget } from '../api/types'
import { computeGauge, gaugeInputs, resetLabel, RESET_PASSED, type GaugeLevel } from '../lib/gauge'
import { minRemaining, percentLabel, resetIn, usageLabel, type ProviderQuota } from '../lib/quotas'
import { useTicker } from '../realtime/context'

const selectBudget = (budget: DispatcherBudget) => budget

const BAR_COLOR: Record<GaugeLevel, string> = {
  ok: 'bg-emerald-400',
  warn: 'bg-amber-400',
  danger: 'bg-rose-400',
  unknown: 'bg-slate-600',
}

const TEXT_COLOR: Record<GaugeLevel, string> = {
  ok: 'text-ink',
  warn: 'text-amber-300',
  danger: 'text-rose-300',
  unknown: 'text-ink-faint',
}

function providerLabel(q: ProviderQuota): string {
  const low = q.provider.toLowerCase()
  if (low.includes('free')) return 'Free LLM'
  if (q.runner === 'gemini' || q.runner === 'antigravity' || low.includes('gemini')) {
    return low === 'gemini' || low === 'antigravity' ? 'Gemini' : q.provider
  }
  return q.provider
}

function levelFromRemaining(remaining: number): GaugeLevel {
  const used = 1 - remaining
  if (used >= 0.85) return 'danger'
  if (used >= 0.65) return 'warn'
  return 'ok'
}

function MiniMeter({ percent, level }: { percent: number | null; level: GaugeLevel }) {
  return (
    <span className="relative inline-block h-1.5 w-9 overflow-hidden rounded-full bg-raised" aria-hidden="true">
      <span className={`block h-full rounded-full ${BAR_COLOR[level]}`} style={{ width: `${percent ?? 0}%` }} />
    </span>
  )
}

function ClaudeWindow({ label, utilization, resetsAtMs, limit }: { label: string; utilization: number | null; resetsAtMs: number | null; limit: number }) {
  const reset = useTicker((nowMs) => resetLabel(resetsAtMs, nowMs))
  const model = computeGauge({ utilization, resetsAtMs, limit }, reset === RESET_PASSED)
  const pct = model.percent === null ? '—' : `${model.percent}%`
  return (
    <span className="inline-flex items-center gap-1" title={`Claude ${label} : ${pct} · ${reset}`}>
      <span className="text-[0.6875rem] text-ink-faint">{label}</span>
      <MiniMeter percent={model.percent} level={model.level} />
      <span className={`text-[0.6875rem] tabular-nums ${TEXT_COLOR[model.level]}`}>{pct}</span>
    </span>
  )
}

function ProviderItem({ quota, nowMs }: { quota: ProviderQuota; nowMs: number }) {
  const label = providerLabel(quota)
  const remaining = minRemaining(quota)
  if (remaining !== null) {
    const used = Math.round(Math.min(1, Math.max(0, 1 - remaining)) * 100)
    const level = levelFromRemaining(remaining)
    const windows = quota.groups.flatMap((g) => g.windows)
    const tip = windows
      .map((w) => {
        const usedLabel = typeof w.remainingFraction === 'number' && Number.isFinite(w.remainingFraction)
          ? `${Math.round(Math.min(1, Math.max(0, 1 - w.remainingFraction)) * 100)}%`
          : '—'
        return `${w.label} (${w.window}) : ${usedLabel} · ${resetIn(w.resetAt, nowMs)}`
      })
      .join('\n')
    return (
      <span className="inline-flex shrink-0 items-center gap-1.5" title={`${quota.provider}\n${tip}`}>
        <span className="text-[0.6875rem] font-medium text-ink-muted">{label}</span>
        <MiniMeter percent={used} level={level} />
        <span className={`text-[0.6875rem] tabular-nums ${TEXT_COLOR[level]}`}>{used}%</span>
      </span>
    )
  }
  if (quota.usage) {
    const u = quota.usage
    const reqs = Number.isFinite(u.requests) ? u.requests : 0
    const toks = Number.isFinite(u.tokens) ? u.tokens : 0
    const reqRatio = u.requestCap && Number.isFinite(u.requestCap) && u.requestCap > 0 ? reqs / u.requestCap : null
    const tokRatio = u.tokenCap && Number.isFinite(u.tokenCap) && u.tokenCap > 0 ? toks / u.tokenCap : null
    const ratio = reqRatio !== null && tokRatio !== null ? Math.max(reqRatio, tokRatio) : (reqRatio ?? tokRatio)
    const pct = ratio !== null && Number.isFinite(ratio) ? Math.round(Math.min(1, Math.max(0, ratio)) * 100) : null
    const level: GaugeLevel = ratio === null || !Number.isFinite(ratio) ? 'ok' : ratio >= 0.85 ? 'danger' : ratio >= 0.65 ? 'warn' : 'ok'
    return (
      <span className="inline-flex shrink-0 items-center gap-1.5" title={`${quota.provider} · ${usageLabel(u)}`}>
        <span className="text-[0.6875rem] font-medium text-ink-muted">{label}</span>
        {pct !== null ? <MiniMeter percent={pct} level={level} /> : null}
        <span className={`text-[0.6875rem] tabular-nums ${TEXT_COLOR[level]}`}>
          {pct !== null ? percentLabel(ratio ?? 0) : usageLabel(u).replace(' ce mois', '')}
        </span>
      </span>
    )
  }
  if (quota.error) {
    return (
      <span className="inline-flex shrink-0 items-center gap-1.5" title={`${quota.provider} : ${quota.error}`}>
        <span className="text-[0.6875rem] font-medium text-ink-muted">{label}</span>
        <span className="text-[0.6875rem] text-ink-faint">—</span>
      </span>
    )
  }
  return null
}

/** Persistent bottom usage bar showing Claude, Gemini and Free LLM quotas on every page. */
export const ProviderUsageBar = memo(function ProviderUsageBar() {
  const budget = useDispatcherBudget(selectBudget)
  const needsHistory = budget.isSuccess && budget.data.live === null
  const history = useLastRateLimit(needsHistory)
  const inputs = gaugeInputs(budget.data, needsHistory ? history.data : null)
  const quotas = useProviderQuotas()
  const nowMs = useTicker((now) => now)
  const providers = (quotas.data ?? []).filter((p) => minRemaining(p) !== null || Boolean(p.usage) || Boolean(p.error))

  return (
    <aside
      aria-label="Utilisation des fournisseurs"
      className="flex shrink-0 items-center gap-3 overflow-x-auto border-t border-line bg-panel px-3 py-1 text-xs whitespace-nowrap"
    >
      <span className="inline-flex shrink-0 items-center gap-2">
        <span className="text-[0.6875rem] font-medium text-ink-muted">Claude</span>
        <ClaudeWindow label="5h" {...inputs.fiveHour} />
        <ClaudeWindow label="7j" {...inputs.sevenDay} />
      </span>
      {providers.map((quota) => (
        <span key={quota.provider} className="inline-flex shrink-0 items-center gap-3">
          <span aria-hidden="true" className="h-3 w-px bg-line" />
          <ProviderItem quota={quota} nowMs={nowMs} />
        </span>
      ))}
    </aside>
  )
})
