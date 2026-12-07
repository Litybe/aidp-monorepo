import { memo } from 'react'
import { useDispatcherBudget, useLastRateLimit, useSubscriptionQuotas } from '../api/queries'
import type { DispatcherBudget } from '../api/types'
import { computeGauge, gaugeInputs, resetLabel, RESET_PASSED, type GaugeLevel } from '../lib/gauge'
import type { SubscriptionQuota } from '../api/generated/SubscriptionQuota'
import type { SubscriptionWindow } from '../api/generated/SubscriptionWindow'
import type { UsageLevel } from '../api/generated/UsageLevel'
import { resetIn } from '../lib/quotas'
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

const LEVEL: Record<UsageLevel, GaugeLevel> = { ok: 'ok', warn: 'warn', critical: 'danger' }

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

function SubscriptionItem({ quota, nowMs }: { quota: SubscriptionQuota; nowMs: number }) {
  const label = quota.subscription === 'antigravity' ? 'Antigravity' : quota.subscription
  const windows = [
    { suffix: '5h', window: quota.fiveHour },
    { suffix: '7j', window: quota.weekly },
  ].filter((item): item is { suffix: string; window: SubscriptionWindow } => item.window !== null)
  if (windows.length === 0) {
    if (!quota.error) return null
    return (
      <span className="inline-flex shrink-0 items-center gap-1.5" title={`${label} : ${quota.error}`}>
        <span className="text-[0.6875rem] font-medium text-ink-muted">{label}</span>
        <span className="text-[0.6875rem] text-ink-faint">—</span>
      </span>
    )
  }
  return (
    <span className="inline-flex shrink-0 items-center gap-2">
      <span className="text-[0.6875rem] font-medium text-ink-muted">{label}</span>
      {windows.map(({ suffix, window }) => {
        const level = LEVEL[window.level]
        return (
          <span key={suffix} className="inline-flex items-center gap-1" title={`${window.label} (${window.window}) : ${window.usedPercent}% · ${resetIn(window.resetsAt, nowMs)}`}>
            <span className="text-[0.6875rem] text-ink-faint">{suffix}</span>
            <MiniMeter percent={window.usedPercent} level={level} />
            <span className={`text-[0.6875rem] tabular-nums ${TEXT_COLOR[level]}`}>{window.usedPercent}%</span>
          </span>
        )
      })}
    </span>
  )
}

/** Persistent bottom usage bar showing the Claude (dispatcher) and daemon-aggregated subscription gauges on every page. */
export const ProviderUsageBar = memo(function ProviderUsageBar() {
  const budget = useDispatcherBudget(selectBudget)
  const needsHistory = budget.isSuccess && budget.data.live === null
  const history = useLastRateLimit(needsHistory)
  const inputs = gaugeInputs(budget.data, needsHistory ? history.data : null)
  const quotas = useSubscriptionQuotas()
  const nowMs = useTicker((now) => now)
  const providers = (quotas.data ?? []).filter((quota) => quota.subscription !== 'claude')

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
        <span key={quota.subscription} className="inline-flex shrink-0 items-center gap-3">
          <span aria-hidden="true" className="h-3 w-px bg-line" />
          <SubscriptionItem quota={quota} nowMs={nowMs} />
        </span>
      ))}
    </aside>
  )
})
