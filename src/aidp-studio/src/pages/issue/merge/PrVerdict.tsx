import type { CheckEntry } from '../../../api/generated/CheckEntry'
import type { DegradedRead } from '../../../api/generated/DegradedRead'
import type { GateItemId } from '../../../api/generated/GateItemId'
import type { PrDetail } from '../../../api/generated/PrDetail'
import { StatusIcon } from '../../../components/StatusIcon'
import { Pill } from '../../../components/ui/Pill'
import { formatDateTime } from '../../../lib/format'
import { safeUrl } from '../../../lib/safeUrl'
import type { IconStatus } from '../../../lib/status'
import { Markdown } from '../markdown'
import { prReports } from './prBody'

const DEGRADED_LABEL: Record<DegradedRead, string> = { checks: 'la CI', reviews: 'les revues', threads: 'les fils de revue', rules: 'les règles de merge' }

const GATE_LABEL: Record<GateItemId, string> = {
  open: 'PR ouverte',
  not_draft: 'Hors brouillon',
  no_changes_requested: 'Aucun changement demandé',
  approved: 'Approbation',
  checks: 'CI',
  no_conflict: 'Sans conflit',
  threads: 'Fils de revue traités',
}

/** The states of a check still to end; any other one without a conclusion counts as failed, as in the daemon. */
const WAITING: ReadonlySet<CheckEntry['status']> = new Set(['QUEUED', 'IN_PROGRESS', 'WAITING', 'PENDING', 'REQUESTED', 'EXPECTED'])

function checkIcon(check: CheckEntry): IconStatus {
  if (check.status === 'SUCCESS' || check.conclusion === 'SUCCESS' || check.conclusion === 'NEUTRAL') return 'success'
  if (check.conclusion === 'SKIPPED') return 'skipped'
  if (check.conclusion !== null || !WAITING.has(check.status)) return 'failure'
  return check.status === 'IN_PROGRESS' ? 'running' : 'pending'
}

/** Can it be merged: the gate conditions, the CI of the head commit, then the reports posted on the PR. */
export function PrVerdict({ detail }: { detail: PrDetail }) {
  const { gate, checks, degraded } = detail.status
  const reports = prReports(detail)
  return (
    <div className="space-y-3 text-sm">
      {degraded.length > 0 ? (
        <p role="alert" className="rounded-md border border-st-failure/60 bg-st-failure/10 px-3 py-2 text-ink">
          Lecture partielle de GitHub : {degraded.map((part) => DEGRADED_LABEL[part]).join(', ')}. Les coches ci-dessous ne le prouvent pas.
        </p>
      ) : null}
      <ul aria-label="Conditions de merge" className="flex flex-wrap gap-x-4 gap-y-1.5 rounded-md border border-line bg-card px-3 py-2">
        {gate.items.map((item) => (
          <li key={item.id} className="flex items-center gap-1.5">
            <StatusIcon status={item.ok ? 'success' : 'failure'} />
            <span className="text-ink">{GATE_LABEL[item.id]}</span>
            {!item.ok && item.reason ? <span className="text-xs text-ink-muted">({item.reason})</span> : null}
          </li>
        ))}
      </ul>
      {checks.runs.length === 0 ? (
        <p className="text-ink-muted">Aucun check de CI sur la tête de la PR.</p>
      ) : (
        <ul aria-label="Résultats de la CI" className="divide-y divide-line rounded-md border border-line bg-card">
          {checks.runs.map((check) => {
            const url = safeUrl(check.url)
            return (
              <li key={`${check.name}-${check.url ?? ''}`} className="flex flex-wrap items-center gap-2 px-3 py-2">
                <StatusIcon status={checkIcon(check)} />
                <span className="min-w-0 flex-1 break-words text-ink">{check.name}</span>
                <span className="font-mono text-xs text-ink-faint">{(check.conclusion ?? check.status).toLowerCase()}</span>
                {url ? (
                  <a href={url} target="_blank" rel="noreferrer noopener" className="text-xs text-accent underline">
                    journal
                  </a>
                ) : null}
              </li>
            )
          })}
        </ul>
      )}
      {reports.map((report) => (
        <details key={report.kind} className="rounded-md border border-line bg-card">
          <summary className="flex min-h-10 cursor-pointer flex-wrap items-center gap-2 px-3 py-2">
            <span className="font-medium text-ink">{report.title}</span>
            {report.stale ? <Pill tone="warn">{report.stale}</Pill> : null}
            <span className="text-xs text-ink-faint">{report.at ? formatDateTime(report.at) : ''}</span>
          </summary>
          <div className="overflow-x-auto border-t border-line px-3 py-2 text-ink-muted">
            <Markdown source={report.body} />
          </div>
        </details>
      ))}
    </div>
  )
}
