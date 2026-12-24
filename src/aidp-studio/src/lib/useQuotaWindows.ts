import { useDispatcherBudget, useLastRateLimit, useSubscriptionQuotas } from '../api/queries'
import type { SubscriptionWindow } from '../api/generated/SubscriptionWindow'
import type { DispatcherBudget } from '../api/types'
import { useTicker } from '../realtime/context'
import { computeGauge, gaugeInputs, isExpired, resetLabel, toResetMs, type GaugeInput, type GaugeLevel } from './gauge'

export interface QuotaWindowView {
  provider: string
  label: string
  /** 0..100 used; null when unknown or when the window has already reset. */
  percent: number | null
  level: GaugeLevel
  /** Time left before the reset, or why there is no measure. */
  sub: string
}

type WindowInput = Omit<GaugeInput, 'limit'>

const selectBudget = (budget: DispatcherBudget) => budget

const fromSubscription = (window: SubscriptionWindow): WindowInput => ({
  utilization: window.usedPercent / 100,
  resetsAtMs: toResetMs(window.resetsAt),
  level: window.level,
})

/** The 5 h and 7 d windows of every subscription: Claude from the dispatcher budget, the others from the daemon's aggregate. */
export function useQuotaWindows(): QuotaWindowView[] {
  const budget = useDispatcherBudget(selectBudget)
  const needsHistory = budget.isSuccess && budget.data.live === null
  const history = useLastRateLimit(needsHistory)
  const claude = gaugeInputs(budget.data, needsHistory ? history.data : null)
  const quotas = useSubscriptionQuotas().data ?? []
  const nowMs = useTicker((now) => Math.floor(now / 60_000) * 60_000)

  const view = (provider: string, label: string, input: WindowInput): QuotaWindowView => {
    const { percent, level } = computeGauge(input, isExpired(input.resetsAtMs, nowMs))
    return { provider, label, percent, level, sub: resetLabel(input.resetsAtMs, nowMs) }
  }
  return [
    view('claude', 'Claude · 5 h', claude.fiveHour),
    view('claude', 'Claude · 7 j', claude.sevenDay),
    ...quotas
      .filter((quota) => quota.subscription !== 'claude')
      .flatMap((quota): QuotaWindowView[] => {
        const { subscription, fiveHour, weekly, error } = quota
        const name = subscription === 'antigravity' ? 'Antigravity' : subscription
        if (!fiveHour && !weekly) return error ? [{ provider: subscription, label: name, percent: null, level: 'unknown', sub: error }] : []
        return [
          ...(fiveHour ? [view(subscription, `${name} · 5 h`, fromSubscription(fiveHour))] : []),
          ...(weekly ? [view(subscription, `${name} · 7 j`, fromSubscription(weekly))] : []),
        ]
      }),
  ]
}

/** The most used window; null when none has a measure. */
export function tightestWindow(windows: readonly QuotaWindowView[]): (QuotaWindowView & { percent: number }) | null {
  return windows.reduce<(QuotaWindowView & { percent: number }) | null>(
    (best, { percent, ...rest }) => (percent !== null && (best === null || percent > best.percent) ? { ...rest, percent } : best),
    null,
  )
}
