import { memo } from 'react'
import { useDispatcherBudget, useLastRateLimit, useSubscriptionQuotas } from '../api/queries'
import type { DispatcherBudget } from '../api/types'
import { computeGauge, gaugeInputs, gaugeLevel, resetLabel, RESET_PASSED, type GaugeInput } from '../lib/gauge'
import { QuotaBar, quotaTextClass } from './QuotaBar'
import { RefreshQuotasButton } from './RefreshQuotasButton'
import type { SubscriptionQuota } from '../api/generated/SubscriptionQuota'
import type { SubscriptionWindow } from '../api/generated/SubscriptionWindow'
import { resetIn } from '../lib/quotas'
import { useTicker } from '../realtime/context'

const selectBudget = (budget: DispatcherBudget) => budget

function ClaudeWindow({ label, utilization, resetsAtMs, level }: { label: string } & GaugeInput) {
  const reset = useTicker((nowMs) => resetLabel(resetsAtMs, nowMs))
  const model = computeGauge({ utilization, resetsAtMs, level }, reset === RESET_PASSED)
  const pct = model.percent === null ? '—' : `${model.percent}%`
  return (
    <span className="inline-flex items-center gap-1" title={`Claude ${label} : ${pct} · ${reset}`}>
      <span className="text-[0.6875rem] text-ink-faint">{label}</span>
      <QuotaBar compact provider="claude" percent={model.percent} level={model.level} label={`Claude ${label}`} />
      <span className={`text-[0.6875rem] tabular-nums ${quotaTextClass(model.level)}`}>{pct}</span>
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
        const level = gaugeLevel(window.level)
        return (
          <span key={suffix} className="inline-flex items-center gap-1" title={`${window.label} (${window.window}) : ${window.usedPercent}% · ${resetIn(window.resetsAt, nowMs)}`}>
            <span className="text-[0.6875rem] text-ink-faint">{suffix}</span>
            <QuotaBar compact provider={quota.subscription} percent={window.usedPercent} level={level} label={`${label} ${suffix}`} />
            <span className={`text-[0.6875rem] tabular-nums ${quotaTextClass(level)}`}>{window.usedPercent}%</span>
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
  const activeFallback = budget.data?.verdict.fallbackFrom && budget.data.verdict.activeProvider ? budget.data.verdict.activeProvider : null

  return (
    <aside
      aria-label="Utilisation des fournisseurs"
      className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-0.5 border-t border-line bg-panel px-3 py-1 text-xs whitespace-nowrap"
    >
      <span className="inline-flex shrink-0 items-center gap-2">
        <span className="text-[0.6875rem] font-medium text-ink-muted">Claude</span>
        <ClaudeWindow label="5h" {...inputs.fiveHour} />
        <ClaudeWindow label="7j" {...inputs.sevenDay} />
      </span>
      {providers.map((quota) => (
        <span key={quota.subscription} className="inline-flex shrink-0 items-center gap-3">
          <span aria-hidden="true" className="h-3 w-px bg-line max-sm:hidden" />
          <SubscriptionItem quota={quota} nowMs={nowMs} />
        </span>
      ))}
      <span className="ml-auto inline-flex shrink-0 items-center gap-2">
        {activeFallback ? (
          <span
            className="font-mono text-[0.6875rem] text-accent"
            title={`Dispatcher basculé sur ${activeFallback}`}
          >
            → {activeFallback}
          </span>
        ) : null}
        <RefreshQuotasButton mode="icon" size="sm" />
      </span>
    </aside>
  )
})
