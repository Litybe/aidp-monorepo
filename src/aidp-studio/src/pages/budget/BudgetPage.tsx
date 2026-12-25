import { PageHeader } from '../../components/ui/PageHeader'
import { CARD, H2, TOUCH_LINK } from '../../components/ui/classes'
import { Link } from '@tanstack/react-router'
import { memo, useState } from 'react'
import { useDispatcherBudget, useLastRateLimit, useProviderQuotas } from '../../api/queries'
import type { DispatcherBudget, ProviderBudgetState } from '../../api/types'
import type { UsageBucket, UsageGroupBy } from '../../api/types/budget'
import { Async } from '../../components/Async'
import { BarChart } from '../../components/BarChart'
import { formatCount, formatDateTime } from '../../lib/format'
import { Gauge } from '../../components/Gauge'
import { QuotasCard } from '../../components/QuotasCard'
import { RefreshQuotasButton } from '../../components/RefreshQuotasButton'
import { StatusDot } from '../../components/StatusDot'
import { gaugeInputs } from '../../lib/gauge'
import { ticketLabel } from '../unity/queries'
import { BudgetSettingsForm } from './BudgetSettingsForm'
import {
  bucketBars,
  dayBars,
  sinceDate,
  topBuckets,
  USAGE_DAYS,
  useAnomalies,
  useBudgetSettings,
  usePixellabBalance,
  useUsage,
} from './queries'


const VERDICT_LABEL: Record<string, string> = {
  allow: 'lancements autorisés',
  conservative: 'prudent',
  wait: 'en attente de fenêtre',
  paused: 'en pause',
  '': 'pas encore de tick',
}

const selectBudget = (budget: DispatcherBudget) => budget

function latestObservedMs(candidates: readonly (string | null | undefined)[]): number | null {
  let best: number | null = null
  for (const value of candidates) {
    if (!value) continue
    const ms = Date.parse(value)
    if (!Number.isNaN(ms) && (best === null || ms > best)) best = ms
  }
  return best
}

function providerDetail(state: ProviderBudgetState): string {
  const parts: string[] = []
  if (state.utilization5h !== null) parts.push(`5 h : ${Math.round(state.utilization5h * 100)} %`)
  if (state.utilization7d !== null) parts.push(`7 j : ${Math.round(state.utilization7d * 100)} %`)
  if (state.utilizationMonthly !== null) parts.push(`mois : ${Math.round(state.utilizationMonthly * 100)} %`)
  if (state.why && (parts.length === 0 || !state.available)) parts.push(state.why)
  return parts.join(' · ') || '—'
}

function providerTone(state: ProviderBudgetState): 'ok' | 'warn' | 'danger' | 'muted' {
  if (!state.available) return 'danger'
  if (state.verdict === 'conservative') return 'warn'
  return 'ok'
}

const GaugesCard = memo(function GaugesCard() {
  const budget = useDispatcherBudget(selectBudget)
  const quotas = useProviderQuotas().data
  const needsHistory = budget.isSuccess && budget.data.live === null
  const history = useLastRateLimit(needsHistory)
  const inputs = gaugeInputs(budget.data, needsHistory ? history.data : null)
  const verdict = budget.data?.verdict
  const observedMs = latestObservedMs([
    budget.data?.live?.observedAt,
    verdict?.observedAt,
    ...(quotas?.map((entry) => entry.fetchedAt) ?? []),
  ])
  const activeFallback = verdict?.fallbackFrom && verdict.activeProvider ? verdict.activeProvider : null
  const chain = verdict?.providers ?? []
  return (
    <section className={CARD} aria-label="Fenêtres et verdict">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <h2 className={`${H2} mb-0`}>Quotas : Claude, Antigravity et fournisseurs</h2>
        <div className="flex items-center gap-2 text-xs text-ink-faint">
          {observedMs !== null ? <span>relevé {formatDateTime(observedMs)}</span> : null}
          <RefreshQuotasButton mode="label" />
        </div>
      </div>
      <p className="mb-2 text-xs text-ink-muted">Claude : fenêtres 5 h et 7 j</p>
      <div className="grid gap-6 sm:grid-cols-2">
        <Gauge label="5h" source={inputs.source} large {...inputs.fiveHour} />
        <Gauge label="7j" source={inputs.source} large {...inputs.sevenDay} />
      </div>
      {verdict ? (
        <dl className="mt-4 grid grid-cols-[10rem_1fr] gap-y-1.5 border-t border-line pt-3 text-sm max-sm:grid-cols-1">
          <dt className="text-ink-muted">Verdict du dispatcher</dt>
          <dd data-testid="verdict" className="flex flex-wrap items-center gap-2">
            <span>{VERDICT_LABEL[verdict.verdict] ?? verdict.verdict}</span>
            {activeFallback ? (
              <span className="font-mono text-xs text-accent">bascule → {activeFallback}</span>
            ) : null}
          </dd>
          <dt className="text-ink-muted">Raison</dt>
          <dd>{verdict.why || '—'}</dd>
          {chain.length > 0 ? (
            <>
              <dt className="text-ink-muted">Chaîne de routage</dt>
              <dd>
                <ul className="flex flex-col gap-1">
                  {chain.map((item) => {
                    const isActive = verdict.activeProvider === item.provider
                    const isFallback = isActive && Boolean(verdict.fallbackFrom)
                    const role = isFallback ? 'actif (bascule)' : isActive ? 'actif' : !item.available ? 'saturé' : 'disponible'
                    const roleClass = isFallback ? 'text-accent' : isActive ? 'text-ok' : !item.available ? 'text-err' : 'text-ink-muted'
                    return (
                      <li key={item.provider} className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs">
                        <StatusDot tone={providerTone(item)} />
                        <span className="font-mono text-[11.5px] text-ink">{item.provider}</span>
                        <span className="text-ink-muted tabular-nums">{providerDetail(item)}</span>
                        <span className={`font-medium ${roleClass}`}>{role}</span>
                      </li>
                    )
                  })}
                </ul>
              </dd>
            </>
          ) : null}
          <dt className="text-ink-muted">Seuils 5h / 7j</dt>
          <dd>
            {Math.round(verdict.limit5h * 100)}% / {Math.round(verdict.limit7d * 100)}%
          </dd>
          <dt className="text-ink-muted">Lancements max</dt>
          <dd>{verdict.maxLaunches}</dd>
        </dl>
      ) : null}
      <QuotasCard embedded />
    </section>
  )
})

const ChartCard = memo(function ChartCard({ title, groupBy, from, bars }: { title: string; groupBy: UsageGroupBy; from: string; bars: (buckets: UsageBucket[]) => ReturnType<typeof bucketBars> }) {
  const query = useUsage(groupBy, from)
  return (
    <section className={CARD} aria-label={title}>
      <h2 className={H2}>{title}</h2>
      <Async query={query} what={title} soft400>
        {(usage) => <BarChart items={bars(usage.buckets)} ariaLabel={title} />}
      </Async>
    </section>
  )
})

const dayItems = (buckets: UsageBucket[]) => dayBars(buckets)
const defaultItems = (buckets: UsageBucket[]) => bucketBars(buckets)

const TopIssues = memo(function TopIssues({ from }: { from: string }) {
  const query = useUsage('ticket', from)
  return (
    <section className={CARD} aria-label="Issues les plus chères">
      <h2 className={H2}>Issues les plus chères</h2>
      <Async query={query} what="Coût par issue" soft400>
        {(usage) => {
          const top = topBuckets(usage.buckets)
          return top.length === 0 ? (
            <p className="text-xs text-ink-faint">aucune donnée</p>
          ) : (
            <table className="w-full text-left text-xs">
              <thead className="text-ink-muted">
                <tr>
                  <th className="font-normal">Issue</th>
                  <th className="text-right font-normal">Tokens</th>
                  <th className="text-right font-normal">Sessions</th>
                </tr>
              </thead>
              <tbody>
                {top.map((bucket) => (
                  <tr key={bucket.key}>
                    <td title={bucket.runs && bucket.runs.length > 0 ? `Runs : ${bucket.runs.join(', ')}` : undefined}>
                      {bucket.key === 'unknown' ? (
                        'inconnue'
                      ) : (
                        <Link to="/issue/$key" params={{ key: bucket.key }} className={`text-accent hover:underline ${TOUCH_LINK}`}>
                          {ticketLabel(bucket.key)}
                        </Link>
                      )}
                    </td>
                    <td className="text-right tabular-nums">{formatCount(bucket.totalTokens)}</td>
                    <td className="text-right tabular-nums">{bucket.sessions}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )
        }}
      </Async>
    </section>
  )
})

function describeBalance(balance: unknown): string {
  if (balance === null || balance === undefined) return 'inconnu'
  if (typeof balance === 'number') return `${balance} générations restantes`
  if (typeof balance === 'string') return balance
  if (typeof balance === 'object') {
    return Object.entries(balance as Record<string, unknown>)
      .filter(([, value]) => typeof value === 'number' || typeof value === 'string')
      .map(([key, value]) => `${key} : ${String(value)}`)
      .join(' · ')
  }
  return 'inconnu'
}

const PixellabCard = memo(function PixellabCard() {
  const query = usePixellabBalance()
  return (
    <section className={CARD} aria-label="Pixellab">
      <h2 className={H2}>Crédits Pixellab</h2>
      <Async query={query} what="Solde Pixellab">
        {(body) => (
          <p>
            {describeBalance(body.balance)}
            {body.minReserve != null ? <span className="text-ink-muted"> · réserve minimale {body.minReserve}</span> : null}
            {body.recordedAt ? <span className="text-xs text-ink-faint"> · relevé {body.recordedAt}</span> : null}
          </p>
        )}
      </Async>
    </section>
  )
})

const AnomaliesCard = memo(function AnomaliesCard() {
  const query = useAnomalies()
  return (
    <section className={CARD} aria-label="Anomalies">
      <h2 className={H2}>Anomalies de coût</h2>
      <Async query={query} what="Anomalies de coût">
        {(items) =>
          items.length === 0 ? (
            <p className="text-ink-muted">Aucune anomalie.</p>
          ) : (
            <ul className="flex flex-col gap-1 text-xs">
              {items.map((item, index) => (
                <li key={`${item.ticketKey ?? ''}${item.at ?? ''}${index}`} className="text-accent">
                  {item.ticketKey ? `${ticketLabel(item.ticketKey)} : ` : ''}
                  {item.message}
                </li>
              ))}
            </ul>
          )
        }
      </Async>
    </section>
  )
})

const SettingsCard = memo(function SettingsCard() {
  const query = useBudgetSettings()
  return (
    <section className={CARD} aria-label="Plafonds">
      <h2 className={H2}>Plafonds et planification</h2>
      <Async query={query} what="Réglages du budget">
        {(settings) => <BudgetSettingsForm settings={settings} />}
      </Async>
    </section>
  )
})

export default function BudgetPage() {
  const [from] = useState(() => sinceDate(USAGE_DAYS, Date.now()))
  return (
    <section className="flex w-full flex-col gap-4">
      <PageHeader title="Budget" />
      <GaugesCard />
      <ChartCard title="Tokens par jour" groupBy="day" from={from} bars={dayItems} />
      <div className="grid gap-4 md:grid-cols-3">
        <ChartCard title="Par route" groupBy="route" from={from} bars={defaultItems} />
        <ChartCard title="Par stage" groupBy="stage" from={from} bars={defaultItems} />
        <ChartCard title="Par modèle" groupBy="model" from={from} bars={defaultItems} />
      </div>
      <TopIssues from={from} />
      <div className="grid gap-4 md:grid-cols-2">
        <PixellabCard />
        <AnomaliesCard />
      </div>
      <SettingsCard />
    </section>
  )
}
