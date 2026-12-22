import { memo } from 'react'
import { computeGauge, resetLabel, RESET_PASSED, type GaugeInput, type GaugeSource } from '../lib/gauge'
import { useTicker } from '../realtime/context'
import { QuotaBar, quotaTextClass } from './QuotaBar'

const SOURCE_LABEL: Record<GaugeSource, string> = {
  live: 'mesure en direct',
  history: 'dernier relevé enregistré',
  none: 'aucun relevé',
}

const RESET_FORMAT = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'short', timeStyle: 'short' })

export interface GaugeProps extends GaugeInput {
  label: string
  source: GaugeSource
  /** Phone top bar: bar and percent only. */
  compact?: boolean
  /** Budget page: a wide bar with the reset under it. */
  large?: boolean
}

/** A Claude window: percent used, colour by the daemon's level, dispatcher threshold mark, live reset countdown. */
export const Gauge = memo(function Gauge({ label, utilization, resetsAtMs, level, limit, source, compact = false, large = false }: GaugeProps) {
  const reset = useTicker((nowMs) => resetLabel(resetsAtMs, nowMs))
  const model = computeGauge({ utilization, resetsAtMs, level }, reset === RESET_PASSED)
  const percentText = model.percent === null ? '—' : `${model.percent}%`
  const title = [
    `${label} : ${percentText} (seuil ${Math.round(limit * 100)}%)`,
    resetsAtMs === null ? 'reset inconnu' : `reset le ${RESET_FORMAT.format(resetsAtMs)}`,
    SOURCE_LABEL[source],
  ].join(' · ')
  const meter = (
    <span className={`relative ${large ? 'block w-full' : 'inline-flex'}`}>
      <QuotaBar provider="claude" percent={model.percent} level={model.level} label={`Fenêtre ${label}`} valueText={`${percentText}, ${reset}`} compact={!large} />
      {/* The threshold mark. */}
      <span aria-hidden="true" className="absolute top-0 h-full w-px bg-ink/40" style={{ left: `${Math.round(limit * 100)}%` }} />
    </span>
  )
  if (large) {
    return (
      <div className="flex min-w-48 flex-1 flex-col gap-1.5" title={title} data-testid={`gauge-${label}`} data-level={model.level}>
        <div className="flex items-baseline justify-between">
          <span className="text-xs font-medium text-ink-muted">Fenêtre {label}</span>
          <span className={`text-lg font-semibold tabular-nums ${quotaTextClass(model.level)}`}>{percentText}</span>
        </div>
        {meter}
        <span className="text-xs text-ink-faint">
          {reset} · seuil {Math.round(limit * 100)}%
        </span>
      </div>
    )
  }
  return (
    <div className="flex items-center gap-1.5" title={title} data-testid={`gauge-${label}`} data-level={model.level}>
      <span className="text-[0.6875rem] font-semibold text-ink-faint">{label}</span>
      {meter}
      <span className={`text-xs tabular-nums ${quotaTextClass(model.level)}`}>{percentText}</span>
      {compact ? null : <span className="hidden text-[0.6875rem] text-ink-faint lg:inline">{reset}</span>}
    </div>
  )
})
