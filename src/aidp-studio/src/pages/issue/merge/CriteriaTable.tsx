import type { ReactNode } from 'react'
import { StatusIcon } from '../../../components/StatusIcon'
import type { IconStatus } from '../../../lib/status'
import { Pill } from '../../../components/ui/Pill'
import { countStatuses, type CriterionRow, type CriterionStatus, type CriterionTest, STATUS_LABEL } from './criteria'

export const STATUS_ICON: Record<CriterionStatus, IconStatus> = {
  pass: 'success',
  fail: 'failure',
  deferred: 'human',
  unverified: 'skipped',
}

const PROOF_PREVIEW = 160

export function StatusBadge({ status }: { status: CriterionStatus }) {
  return (
    <span className="inline-flex items-center gap-1.5 whitespace-nowrap">
      <StatusIcon status={STATUS_ICON[status]} />
      <span>{STATUS_LABEL[status]}</span>
    </span>
  )
}

/** « 5 réussis · 1 reporté · 0 échoué · 2 non vérifiés » for the strip above the page. */
export function CriteriaSummary({ rows }: { rows: readonly CriterionRow[] }) {
  const counts = countStatuses(rows)
  if (rows.length === 0) return <span className="text-ink-muted">Aucun critère d'acceptation trouvé dans l'issue.</span>
  const order: CriterionStatus[] = ['pass', 'fail', 'deferred', 'unverified']
  return (
    <span className="flex flex-wrap items-center gap-x-4 gap-y-1">
      {order.map((status) => (
        <span key={status} className={`inline-flex items-center gap-1.5 ${counts[status] === 0 ? 'text-ink-faint' : 'text-ink'}`}>
          <StatusIcon status={STATUS_ICON[status]} />
          <span>
            {counts[status]} {STATUS_LABEL[status]}
          </span>
        </span>
      ))}
    </span>
  )
}

function TestList({ row }: { row: CriterionRow }) {
  return (
    <ul aria-label={`Tests de ${row.id}`} className="divide-y divide-line rounded-md border border-line bg-raised">
      {row.tests.map((test: CriterionTest, index) => (
        <li key={index} className="space-y-1 px-3 py-2">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <span className="min-w-0 flex-1 basis-60 font-mono text-xs break-words text-ink">{test.name}</span>
            {test.kind !== '' ? <Pill>{test.kind}</Pill> : null}
            <span className="text-xs">
              <StatusBadge status={test.status} />
            </span>
          </div>
          {test.details.map((detail, line) => (
            <p key={line} className="break-words">
              {detail}
            </p>
          ))}
          {test.where !== '' || (test.status === 'unverified' && test.raw !== '') ? (
            <p className="text-xs break-words text-ink-faint">
              {[test.where, test.status === 'unverified' && test.raw !== '' ? `statut brut « ${test.raw} »` : ''].filter(Boolean).join(' · ')}
            </p>
          ) : null}
        </li>
      ))}
    </ul>
  )
}

function Proof({ row }: { row: CriterionRow }) {
  if (row.proof === '' && row.tests.length === 0 && row.status === 'unverified') {
    return <span className="text-ink-faint">Aucun résultat trouvé dans les stages.</span>
  }
  const long = row.proof.length > PROOF_PREVIEW
  return (
    <div className="space-y-1 text-ink-soft">
      {row.proof !== '' ? (
        long ? (
          <details>
            <summary className="min-h-10 cursor-pointer py-1">
              {row.proof.slice(0, PROOF_PREVIEW)}… <span className="text-accent">voir tout</span>
            </summary>
            <p className="mt-1">{row.proof}</p>
          </details>
        ) : (
          <p className="break-words">{row.proof}</p>
        )
      ) : null}
      {row.tests.length > 0 ? <TestList row={row} /> : null}
      {row.source ? (
        <p className="text-xs text-ink-faint">
          {row.source}
          {row.status === 'unverified' && row.raw ? ` · statut brut « ${row.raw} »` : ''}
        </p>
      ) : null}
    </div>
  )
}

const GRID = 'md:grid md:grid-cols-[4.5rem_minmax(0,1fr)_11rem] md:gap-x-4 md:gap-y-2'

/** The criteria with their result, each followed by its proofs: a table on a wide screen, one card per criterion on a phone. */
export function CriteriaTable({ rows, media }: { rows: readonly CriterionRow[]; media?: (id: string) => ReactNode }) {
  if (rows.length === 0) return <p className="text-sm text-ink-muted">Aucun critère d'acceptation trouvé dans l'issue.</p>
  return (
    <div role="table" aria-label="Critères d'acceptation" className="text-sm">
      <div role="row" className={`hidden border-b border-line px-3 pb-2 text-xs font-semibold tracking-wide text-ink-faint uppercase ${GRID}`}>
        <span role="columnheader">Critère</span>
        <span role="columnheader">Libellé</span>
        <span role="columnheader">Résultat</span>
        <span role="columnheader" className="sr-only">
          Preuves
        </span>
      </div>
      <div role="rowgroup" className="space-y-2 md:space-y-0">
        {rows.map((row) => (
          <div
            key={row.id}
            role="row"
            className={`space-y-1.5 rounded-md border px-3 py-2.5 md:rounded-none md:border-0 md:border-b md:border-line ${GRID} ${
              row.status === 'fail' ? 'border-st-failure/60 bg-st-failure/10' : 'border-line bg-card'
            }`}
          >
            <div className="flex items-center justify-between gap-2 md:contents">
              <span role="cell" className="font-mono font-semibold text-ink">
                {row.id}
              </span>
              <span role="cell" className="md:order-3">
                <StatusBadge status={row.status} />
              </span>
            </div>
            <p role="cell" className="text-ink-soft md:order-2">
              {row.label !== '' ? row.label : <span className="text-ink-faint">{row.listed ? '' : 'Vérification des stages, absente de l\'issue.'}</span>}
            </p>
            <div role="cell" className="md:order-4 md:col-span-2 md:col-start-2">
              <Proof row={row} />
              {media?.(row.id)}
            </div>
          </div>
        ))}
      </div>
    </div>
  )
}
