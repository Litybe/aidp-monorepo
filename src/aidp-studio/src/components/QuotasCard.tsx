import { memo } from 'react'
import { useProviderQuotas } from '../api/queries'
import { percentLabel, resetIn, usageLabel } from '../lib/quotas'
import { useTicker } from '../realtime/context'
import { Card } from './ui/Card'

export const QuotasCard = memo(function QuotasCard() {
  const quotas = useProviderQuotas().data
  const nowMs = useTicker((now) => Math.floor(now / 60_000) * 60_000)
  if (!quotas || quotas.length === 0) return null
  return (
    <Card title="Quotas fournisseurs" icon="budget">
      <div className="flex flex-col gap-4">
        {quotas.map((quota) => (
          <section key={quota.provider} className="space-y-2" aria-label={`Quotas ${quota.provider}`}>
            <h3 className="text-xs font-semibold text-ink">{quota.provider}</h3>
            {quota.error ? <p className="text-xs text-ink-faint">{quota.error}</p> : null}
            {quota.groups.map((group) => (
              <div key={group.name} className="space-y-1.5">
                <p className="text-xs text-ink-muted">{group.name}</p>
                {group.windows.map((window) => {
                  const fraction = window.remainingFraction
                  const percent = fraction === null ? 0 : Math.round(Math.min(1, Math.max(0, fraction)) * 100)
                  return (
                    <div key={window.id} className="space-y-0.5">
                      <div className="flex justify-between gap-2 text-xs text-ink-soft">
                        <span className="min-w-0 truncate">{window.label}</span>
                        <span className="shrink-0">{fraction === null ? '—' : percentLabel(fraction)}</span>
                      </div>
                      <div className="h-1.5 overflow-hidden rounded-full bg-raised" role="meter" aria-label={window.label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent}>
                        <div className={`h-full rounded-full ${percent < 15 ? 'bg-rose-400' : percent < 40 ? 'bg-amber-400' : 'bg-emerald-400'}`} style={{ width: `${percent}%` }} />
                      </div>
                      <p className="text-xs text-ink-faint">{resetIn(window.resetAt, nowMs)}</p>
                    </div>
                  )
                })}
              </div>
            ))}
            {quota.usage ? <p className="text-xs text-ink-muted">{usageLabel(quota.usage)}</p> : null}
          </section>
        ))}
      </div>
    </Card>
  )
})
