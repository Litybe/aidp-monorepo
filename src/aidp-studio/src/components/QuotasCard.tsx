import { memo, type ReactNode } from 'react'
import { useProviderQuotas } from '../api/queries'
import { gaugeLevel } from '../lib/gauge'
import { percentLabel, resetIn, usageLabel } from '../lib/quotas'
import { useTicker } from '../realtime/context'
import { QuotaBar } from './QuotaBar'
import { Card } from './ui/Card'

/** `embedded`: bare body, to sit inside another card (Budget's unified quotas card). */
export const QuotasCard = memo(function QuotasCard({ embedded = false }: { embedded?: boolean }) {
  const quotas = useProviderQuotas().data
  const nowMs = useTicker((now) => Math.floor(now / 60_000) * 60_000)
  if (!quotas || quotas.length === 0) return null
  const Wrap = embedded ? EmbeddedWrap : CardWrap
  return (
    <Wrap>
      <div className="flex flex-col gap-4">
        {quotas.map((quota) => (
          <section key={quota.provider} className="space-y-2" aria-label={`Quotas ${quota.provider}`}>
            <h3 className="text-xs font-semibold text-ink">{quota.provider}</h3>
            {quota.error ? <p className="text-xs text-ink-faint">{quota.error}</p> : null}
            {quota.groups.map((group) => (
              <div key={group.name} className="space-y-1.5">
                <p className="text-xs text-ink-muted">{group.name}</p>
                {group.windows.map((window) => {
                  const used = window.remainingFraction === null ? null : 1 - window.remainingFraction
                  return (
                    <div key={window.id} className="space-y-0.5">
                      <div className="flex justify-between gap-2 text-xs text-ink-soft">
                        <span className="min-w-0 truncate">{window.label}</span>
                        <span className="shrink-0">{used === null ? '—' : `${percentLabel(used)} utilisé`}</span>
                      </div>
                      <QuotaBar provider={quota.provider} percent={used === null ? null : Math.round(used * 100)} level={used === null ? 'unknown' : gaugeLevel(window.level)} label={window.label} />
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
    </Wrap>
  )
})

const CardWrap = ({ children }: { children: ReactNode }) => (
  <Card title="Quotas fournisseurs" icon="budget">
    {children}
  </Card>
)
const EmbeddedWrap = ({ children }: { children: ReactNode }) => <div className="mt-4 border-t border-line pt-3">{children}</div>
