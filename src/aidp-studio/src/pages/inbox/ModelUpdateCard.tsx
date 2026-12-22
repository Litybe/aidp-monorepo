import { useState } from 'react'
import { apiPost, routes, useApiAction } from '../../api/actions'
import { useModelUpdate } from '../../api/f1queries'
import type { ModelUpdatePrice, ModelUpdateProposal } from '../../api/types'
import { FeedbackLine } from '../../components/ActionControls'
import { SBTN_PRIMARY, SBTN_SECONDARY } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'

function formatPrice(price?: ModelUpdatePrice | null): string {
  if (!price) return 'prix absent'
  return `in ${price.input} / out ${price.output}`
}

function statusBadge(proposal: ModelUpdateProposal) {
  if (proposal.status === 'applying') return <Pill tone="accent">Application en cours…</Pill>
  if (proposal.status === 'failed') return <Pill tone="danger">Échec</Pill>
  if (proposal.status === 'applied') return <Pill tone="ok">Appliqué</Pill>
  if (proposal.status === 'ignored') return <Pill tone="muted">Ignoré</Pill>
  return <Pill tone="warn">En attente</Pill>
}

function buildMapPayload(choices: Record<string, string>): Record<string, string> | undefined {
  const map: Record<string, string> = {}
  for (const [codenameId, oldId] of Object.entries(choices)) {
    if (oldId) map[oldId] = codenameId
  }
  return Object.keys(map).length > 0 ? map : undefined
}

export function ModelUpdateBody({
  compact = false,
}: {
  compact?: boolean
}) {
  const query = useModelUpdate(true)
  const proposal = query.data
  const [choices, setChoices] = useState<Record<string, string>>({})
  const decide = useApiAction(async (decision: 'apply' | 'ignore') => {
    const map = decision === 'apply' ? buildMapPayload(choices) : undefined
    await apiPost(routes.modelUpdateDecide, map ? { decision, map } : { decision })
    await query.refetch()
  })

  if (query.isPending) {
    return <p className="text-xs text-ink-faint">Chargement de la proposition…</p>
  }
  if (query.isError || !proposal) {
    return <p className="text-xs text-err">Proposition illisible{query.isError ? ` : ${query.error.message}` : ''}</p>
  }

  const busy = proposal.status === 'applying' || decide.feedback.pending
  const hasAnyReplacement = proposal.changes.length > 0 || Object.values(choices).some(Boolean)
  const pad = compact ? 'space-y-3' : 'space-y-4'

  return (
    <div className={pad}>
      <div className="flex flex-wrap items-center gap-2">
        <span className="inline-flex items-center gap-1.5 text-sm font-semibold text-ink">
          <Icon name="sparkles" size={15} className="text-accent" />
          Nouveau modèle
        </span>
        {statusBadge(proposal)}
        <span className="font-mono text-[11px] text-ink-faint">{proposal.id}</span>
      </div>

      {proposal.status === 'failed' && proposal.message ? (
        <p className="rounded-sm border border-line-strong bg-card px-3 py-2 text-xs text-err" role="alert">
          {proposal.message}
        </p>
      ) : null}

      {proposal.status === 'applying' ? (
        <p className="text-xs text-ink-muted" role="status">
          Test et application en cours en arrière-plan…
        </p>
      ) : null}

      {proposal.changes.length > 0 ? (
        <div className="space-y-2">
          <h3 className="text-[11px] font-semibold tracking-wide text-ink-faint uppercase">Remplacements détectés</h3>
          <ul className="space-y-1.5">
            {proposal.changes.map((change) => (
              <li
                key={`${change.provider}:${change.old}:${change.new}`}
                className="rounded-sm border border-line bg-card px-3 py-2 text-xs"
              >
                <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                  <span className="font-mono text-ink-muted break-all">{change.old}</span>
                  <span className="text-ink-faint">→</span>
                  <span className="font-mono font-medium text-ink break-all">{change.new}</span>
                  {change.releaseDate ? (
                    <span className="ml-auto font-mono text-[11px] text-ink-faint">{change.releaseDate}</span>
                  ) : null}
                </div>
                <p className="mt-1 font-mono text-[11px] text-ink-faint">
                  {formatPrice(change.oldPrice)} → {formatPrice(change.newPrice)}
                </p>
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      {proposal.codenames.length > 0 ? (
        <div className="space-y-2">
          <h3 className="text-[11px] font-semibold tracking-wide text-ink-faint uppercase">Nouveaux noms de code</h3>
          <ul className="space-y-2">
            {proposal.codenames.map((codename) => (
              <li key={codename.id} className="rounded-sm border border-line bg-card px-3 py-2 text-xs">
                <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                  <span className="font-mono font-medium text-ink break-all">{codename.id}</span>
                  {codename.releaseDate ? (
                    <span className="ml-auto font-mono text-[11px] text-ink-faint">{codename.releaseDate}</span>
                  ) : null}
                </div>
                <p className="mt-1 font-mono text-[11px] text-ink-faint">{formatPrice(codename.price)}</p>
                {codename.replaceable.length > 0 ? (
                  <label className="mt-2 flex flex-wrap items-center gap-2 text-ink-muted">
                    <span>Remplace</span>
                    <select
                      aria-label={`Remplace pour ${codename.id}`}
                      value={choices[codename.id] ?? ''}
                      disabled={busy}
                      onChange={(event) =>
                        setChoices((prev) => ({ ...prev, [codename.id]: event.target.value }))
                      }
                      className="min-w-0 flex-1 rounded-sm border border-line-strong bg-canvas px-2 py-1.5 font-mono text-xs text-ink sm:max-w-xs"
                    >
                      <option value="">Ne pas remplacer</option>
                      {codename.replaceable.map((oldId) => (
                        <option key={oldId} value={oldId}>
                          {oldId}
                        </option>
                      ))}
                    </select>
                  </label>
                ) : null}
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      <FeedbackLine feedback={decide.feedback} />

      <div className="flex flex-wrap items-center gap-2 pt-1">
        <button
          type="button"
          className={SBTN_PRIMARY}
          disabled={busy || !hasAnyReplacement}
          onClick={() => decide.run('apply')}
        >
          <Icon name="check" size={14} />
          Appliquer
        </button>
        <button
          type="button"
          className={SBTN_SECONDARY}
          disabled={busy}
          onClick={() => decide.run('ignore')}
        >
          <Icon name="x" size={14} />
          Ignorer
        </button>
      </div>
    </div>
  )
}
