import { useQuery } from '@tanstack/react-query'
import { useCallback, useState, type ReactNode } from 'react'
import { routes } from '../../api/actions'
import type { SubagentUsage } from '../../api/generated/SubagentUsage'
import { apiGet } from '../../api/http'
import { Button } from '../../components/ui/Button'
import { Icon } from '../../components/ui/Icon'
import { formatTokens, formatUsd } from '../../lib/format'
import { TranscriptView } from './SessionDetails'
import { matchSubagentUsage, parseHeaderStartedMs } from './subagentTranscript'
import type { SubagentControls, SubagentRow, SubagentState } from './SubagentsStatusPanel'

const STATE_LABEL: Record<SubagentState, string> = { running: 'En cours', done: 'Terminé', blocked: 'Bloqué', failed: 'Échec' }
const STATE_PILL: Record<SubagentState, string> = {
  running: 'bg-accent/15 text-accent',
  done: 'bg-ok/15 text-ok',
  blocked: 'bg-err/15 text-err',
  failed: 'bg-err/15 text-err',
}

const FINE_USD = new Intl.NumberFormat('fr-FR', { style: 'currency', currency: 'USD', minimumFractionDigits: 4, maximumFractionDigits: 4 })

function formatCost(costUsd: number): string {
  return costUsd > 0 && costUsd < 0.01 ? FINE_USD.format(costUsd) : formatUsd(costUsd)
}

function durationLabel(from: number | null, now: number): string {
  if (from === null || now < from) return ''
  const s = Math.floor((now - from) / 1000)
  return s >= 60 ? `${Math.floor(s / 60)} min ${String(s % 60).padStart(2, '0')} s` : `${s} s`
}

/** Right split detail pane of a selected sub-agent: state, raw model ID, tokens/cost (P4), structured live journal (P3), children and result. */
export function SubagentDetailPane({
  sessionId,
  row,
  now,
  children,
  onBack,
  onSteer,
  onStop,
}: {
  sessionId: string
  row: SubagentRow
  now: number
  children?: ReactNode
  onBack: () => void
} & SubagentControls) {
  const [transcriptStarted, setTranscriptStarted] = useState<string | undefined>(undefined)
  const handleMeta = useCallback((meta: Record<string, string>) => {
    setTranscriptStarted((prev) => (prev === meta['started'] ? prev : meta['started']))
  }, [])
  const [steerText, setSteerText] = useState('')
  const usages = useQuery({
    queryKey: ['subagent-usage', sessionId],
    queryFn: ({ signal }) => apiGet<SubagentUsage[]>(routes.subagentUsage(sessionId), signal),
    staleTime: 10_000,
    retry: false,
  })
  const anchorMs = parseHeaderStartedMs(transcriptStarted) ?? row.startedAt
  const matched = usages.data ? matchSubagentUsage(usages.data, anchorMs, row.model) : null
  const totalTokens = matched ? matched.inputTokens + matched.outputTokens + matched.cacheReadTokens + matched.cacheWriteTokens : 0
  const dur = row.state === 'running' ? durationLabel(row.startedAt, now) : ''

  return (
    <div className="flex h-full min-h-0 flex-col" data-testid="subagent-detail-pane">
      <div className="flex shrink-0 items-center gap-2 border-b border-line px-2 py-1.5">
        <Button variant="bare" size="sm" className="flex items-center gap-1 text-xs text-ink-muted hover:text-ink" onClick={onBack}>
          <Icon name="chevronLeft" size={14} />
          Vue d’ensemble
        </Button>
      </div>
      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto p-3 text-xs">
        <div className="flex flex-wrap items-center gap-1.5">
          <span className={`inline-flex items-center gap-1 rounded-full px-1.5 text-[11px] leading-5 ${STATE_PILL[row.state]}`}>
            {row.state === 'running' ? <span aria-hidden="true" className="size-2 animate-spin rounded-full border-[1.5px] border-line-strong border-t-current" /> : <span aria-hidden="true" className="size-1.5 rounded-full bg-current" />}
            {STATE_LABEL[row.state]}
          </span>
          {row.model ? (
            <span className="rounded-xs border border-line bg-card px-1.5 py-0.5 font-mono text-[11px] text-ink-muted" title={`Modèle du sous-agent : ${row.model}`}>
              {row.model}
            </span>
          ) : null}
          {dur ? <span className="ml-auto font-mono text-[11px] tabular-nums text-ink-faint">{dur}</span> : null}
        </div>
        <h3 className="m-0 text-sm font-semibold break-words text-ink">{row.label || row.id}</h3>
        {matched ? (
          <section aria-label="Consommation du sous-agent" className="rounded-card border border-line bg-card px-2.5 py-2">
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <span className="font-medium text-ink-muted">
                {matched.isBatch ? `Coût estimé (lot de ${matched.batchCount})` : 'Coût estimé'}
              </span>
              <span className="font-mono text-[12px] font-medium tabular-nums text-ink">{formatCost(matched.costUsd)}</span>
            </div>
            <dl className="mt-1 flex flex-wrap gap-x-3 gap-y-0.5 font-mono text-[11px] tabular-nums text-ink-faint">
              <div><dt className="sr-only">Total</dt><dd>{formatTokens(totalTokens)}</dd></div>
              <div><dt className="inline">in </dt><dd className="inline">{formatTokens(matched.inputTokens)}</dd></div>
              <div><dt className="inline">out </dt><dd className="inline">{formatTokens(matched.outputTokens)}</dd></div>
              {matched.cacheReadTokens > 0 ? <div><dt className="inline">cache </dt><dd className="inline">{formatTokens(matched.cacheReadTokens)}</dd></div> : null}
              {matched.cacheWriteTokens > 0 ? <div><dt className="inline">cache+ </dt><dd className="inline">{formatTokens(matched.cacheWriteTokens)}</dd></div> : null}
            </dl>
          </section>
        ) : null}
        {row.transcript ? (
          <section aria-label="Activité en direct" className="overflow-hidden rounded-card border border-line bg-card">
            <TranscriptView sessionId={sessionId} path={row.transcript} onMeta={handleMeta} />
          </section>
        ) : null}
        {children ? (
          <section aria-label="Appels du sous-agent">
            <h4 className="mb-1 text-[11px] font-medium text-accent">Appels du sous-agent</h4>
            <ul className="space-y-1 border-l border-line pl-2">{children}</ul>
          </section>
        ) : null}
        {row.result ? (
          <section aria-label="Résultat">
            <h4 className="mb-1 text-[11px] font-medium text-accent">Résultat</h4>
            <pre className="m-0 max-h-64 overflow-auto rounded-card border border-line bg-canvas p-2.5 font-mono text-[11px] break-words whitespace-pre-wrap text-ink-soft">{row.result}</pre>
          </section>
        ) : null}
      </div>
      {row.state === 'running' && (onSteer || onStop) ? (
        <form
          className="flex shrink-0 items-center gap-1.5 border-t border-line bg-card px-2.5 py-2"
          onSubmit={(event) => {
            event.preventDefault()
            const text = steerText.trim()
            if (!text || !onSteer) return
            onSteer(row.id, text)
            setSteerText('')
          }}
        >
          {onSteer ? (
            <>
              <input
                value={steerText}
                onChange={(event) => setSteerText(event.target.value)}
                placeholder="Consigne via le parent…"
                aria-label="Consigne"
                className="h-7 min-w-0 flex-1 rounded-sm border border-line-strong bg-canvas px-2 text-xs text-ink"
              />
              <Button type="submit" size="xs" disabled={steerText.trim() === ''}>Steer</Button>
            </>
          ) : null}
          {onStop ? (
            <Button size="xs" title="Envoie la consigne d'arrêt à l'agent actif de la session, pas au sous-agent directement." onClick={() => onStop(row.id)}>Stop</Button>
          ) : null}
        </form>
      ) : null}
    </div>
  )
}
