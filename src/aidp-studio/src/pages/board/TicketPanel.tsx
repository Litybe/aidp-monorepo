import { Button } from '../../components/ui/Button'
import { useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ticketMayHavePr, useFlow, useTicketCosts, useTicketPr } from '../../api/f1queries'
import type { QueueEntry, Ticket } from '../../api/types'
import { StatusIcon } from '../../components/StatusIcon'
import { BUTTON, BUTTON_PRIMARY } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { stepIconStatus } from '../../lib/status'
import { prefetchIssueProps } from '../prefetchProps'
import { buildJobs } from '../issue/flowJobs'
import { columnOf, COLUMNS, displayTitle, ticketNumber } from './columns'
import { prRepoFromUrl } from '../diff/diffModel'
import { CardActions, costLabel } from './TicketCard'
import { ticketIconStatus } from './ticketStatus'
import { TicketLinksSection } from './TicketLinksSection'

interface TicketPanelProps {
  ticket: Ticket
  queue: readonly QueueEntry[]
  onClose: () => void
}

export function TicketPanel({ ticket, queue, onClose }: TicketPanelProps) {
  const queryClient = useQueryClient()
  const flow = useFlow(ticket.key).data
  const pr = useTicketPr(ticket.key, ticketMayHavePr(ticket, flow)).data
  const cost = useTicketCosts(ticket.key)
  const warmIssue = prefetchIssueProps(ticket.key, queryClient, Boolean(flow || ticket.flowSummary))
  const colId = columnOf(ticket)
  const colLabel = COLUMNS.find((c) => c.id === colId)?.label ?? ticket.status
  const branch = ticket.branch ?? pr?.head?.ref ?? null
  const costStr = costLabel(cost)
  const steps = flow ? buildJobs(flow).flatMap((j) => j.steps) : []
  const failures = steps.filter((s) => (s.status === 'failed' || s.status === 'escalated') && (s.state?.detail || s.state?.reason))

  return (
    <aside className="flex w-[340px] shrink-0 flex-col border-l border-line bg-panel min-h-0 overflow-hidden" aria-label={`Détails ${ticketNumber(ticket)}`}>
      <div className="flex flex-col gap-1.5 border-b border-line px-3.5 py-2.5">
        <div className="flex items-center gap-2">
          <span className="font-mono text-xs text-ink-muted">{ticketNumber(ticket)}</span>
          <StatusIcon status={ticketIconStatus(ticket)} size={12} />
          <span className="flex-1" />
          <Button
            onClick={onClose}
            aria-label="Fermer le panneau"
            variant="icon"
            size="sm"
          >
            <Icon name="x" size={14} />
          </Button>
        </div>
        <h2 className="text-[20px] leading-tight font-semibold text-ink">
          <Link to="/issue/$key" params={{ key: ticket.key }} className="hover:text-accent" {...warmIssue}>
            {displayTitle(ticket.summary)}
          </Link>
        </h2>
      </div>

      <div className="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto px-3.5 py-3">
        <dl className="grid grid-cols-[70px_1fr] items-center gap-x-2 gap-y-1.5 text-[12.5px]">
          <dt className="text-ink-faint">Colonne</dt>
          <dd className="text-ink">{colLabel}</dd>
          {pr?.number ? (
            <>
              <dt className="text-ink-faint">PR</dt>
              <dd className="flex items-center gap-1.5 font-mono text-xs text-ink">
                <Icon name="pr" size={12} className="text-ink-faint" />
                <span>#{pr.number}</span>
                {typeof pr.additions === 'number' ? <span className="text-ok">+{pr.additions}</span> : null}
                {typeof pr.deletions === 'number' ? <span className="text-err">−{pr.deletions}</span> : null}
              </dd>
            </>
          ) : null}
          {branch ? (
            <>
              <dt className="text-ink-faint">Branche</dt>
              <dd className="flex min-w-0 items-center gap-1.5 font-mono text-xs text-ink">
                <Icon name="branch" size={12} className="text-ink-faint" />
                <span className="truncate">{branch}</span>
              </dd>
            </>
          ) : null}
          {costStr ? (
            <>
              <dt className="text-ink-faint">Coût</dt>
              <dd className="font-mono text-xs text-ink">{costStr}</dd>
            </>
          ) : null}
        </dl>

        {steps.length > 0 && flow ? (
          <section className="flex flex-col gap-1">
            <h3 className="border-b border-line pb-1 text-[13px] font-semibold text-ink">Déroulé</h3>
            <div className="flex flex-col">
              {steps.map((step) => (
                <div key={step.id} className="grid h-[26px] grid-cols-[16px_1fr_auto] items-center gap-2 text-[12.5px]">
                  <StatusIcon status={stepIconStatus(step.status)} size={12} />
                  <span className="truncate font-mono text-xs text-ink">{step.id}</span>
                  <span className="font-mono text-[11px] text-ink-faint">{step.status}</span>
                </div>
              ))}
            </div>
          </section>
        ) : null}

        {failures.length > 0 ? (
          <section className="flex flex-col gap-1">
            <h3 className="border-b border-line pb-1 text-[13px] font-semibold text-ink">Échecs</h3>
            <div className="rounded-sm border border-err/50 bg-err/10 p-2 font-mono text-xs text-err">
              {failures.map((f) => (
                <p key={f.id} className="truncate">
                  {f.id}: {f.state?.reason || f.state?.detail}
                </p>
              ))}
            </div>
          </section>
        ) : null}

        <CardActions ticket={ticket} queue={queue} />
        <TicketLinksSection ticket={ticket} />
      </div>

      <div className="mt-auto flex items-center gap-1.5 border-t border-line px-3.5 py-2.5">
        <Link to="/issue/$key" params={{ key: ticket.key }} className={`${BUTTON_PRIMARY} flex-1 justify-center`} {...warmIssue}>
          Ouvrir la session
        </Link>
        <Link
          to="/diff"
          search={{
            key: ticket.key,
            ...(pr?.number && prRepoFromUrl(pr.url) ? { repo: prRepoFromUrl(pr.url) ?? undefined, number: pr.number } : {}),
          }}
          className={BUTTON}
        >
          <Icon name="pr" size={13} />
          Voir le diff
        </Link>
      </div>
    </aside>
  )
}
