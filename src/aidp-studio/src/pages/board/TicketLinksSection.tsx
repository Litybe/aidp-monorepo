import { Button } from '../../components/ui/Button'
import { Select } from '../../components/ui/Fields'
import { useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { apiPut } from '../../api/http'
import { routes, useApiAction } from '../../api/actions'
import { useTicket, useTickets } from '../../api/f1queries'
import { queryKeys } from '../../api/queries'
import type { Ticket, TicketLinksBody } from '../../api/types'
import { FeedbackLine } from '../../components/ActionControls'
import { Icon } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'
import { displayTitle } from './columns'
import { linkCandidates, localLinks, withBlocker, withoutBlocker } from './ticketLinks'

const ROW = 'flex min-h-11 items-center gap-2 text-[12.5px]'

/** Panel section: parent, sub-tasks and « bloqué par » of a ticket, with add / remove of the local links. */
export function TicketLinksSection({ ticket }: { ticket: Ticket }) {
  const queryClient = useQueryClient()
  const children = useTicket(ticket.key).data?.ticket.children ?? []
  const all = useTickets().data ?? []
  const [picked, setPicked] = useState('')
  const save = useApiAction(async (links: TicketLinksBody) => {
    await apiPut(routes.ticketLinks(ticket.key), links)
    await queryClient.invalidateQueries({ queryKey: queryKeys.tickets })
  })
  const current = localLinks(ticket)
  const blockers = ticket.blockedBy ?? []
  const local = new Set(current.blockedBy)
  const candidates = linkCandidates(ticket, all)

  return (
    <section className="flex flex-col gap-2" aria-label="Sous-tâches et dépendances">
      <h3 className="border-b border-line pb-1 text-[13px] font-semibold text-ink">Sous-tâches et dépendances</h3>
      {ticket.parent ? (
        <p className={ROW}>
          <span className="w-20 shrink-0 text-ink-faint">Parent</span>
          <span className="font-mono text-xs text-ink">{ticket.parent}</span>
        </p>
      ) : null}
      <div className="flex flex-col">
        <span className="text-ink-faint text-[12.5px]">Sous-tâches</span>
        {children.length === 0 ? <span className="text-[12.5px] text-ink-muted">Aucune.</span> : null}
        {children.map((child) => (
          <p key={child.key} className={ROW}>
            <span className="font-mono text-xs text-ink-muted">{child.key}</span>
            <span className="min-w-0 flex-1 truncate text-ink" title={child.summary}>
              {displayTitle(child.summary)}
            </span>
            <Pill tone={child.status === 'done' ? 'ok' : 'muted'}>{child.status}</Pill>
          </p>
        ))}
      </div>
      <div className="flex flex-col">
        <span className="text-ink-faint text-[12.5px]">Bloqué par</span>
        {blockers.length === 0 ? <span className="text-[12.5px] text-ink-muted">Rien ne bloque ce ticket.</span> : null}
        {blockers.map((blocker) => (
          <p key={blocker.key} className={ROW}>
            <span className="font-mono text-xs text-ink">{blocker.key}</span>
            <Pill tone={blocker.state === 'closed' ? 'ok' : 'warn'}>{blocker.state === 'closed' ? 'terminé' : 'en cours'}</Pill>
            <span className="flex-1" />
            {local.has(blocker.key) ? (
              <Button
                variant="bare"
                className="grid size-11 place-items-center rounded-sm text-ink-faint hover:bg-raised hover:text-ink"
                aria-label={`Retirer le blocage ${blocker.key}`}
                disabled={save.feedback.pending}
                onClick={() => save.run(withoutBlocker(current, blocker.key))}
              >
                <Icon name="x" size={14} />
              </Button>
            ) : (
              <span className="text-[11px] text-ink-faint">GitHub</span>
            )}
          </p>
        ))}
      </div>
      <div className="flex items-center gap-2">
        <Select
          className="min-h-11 min-w-0 flex-1"
          aria-label="Ajouter un blocage"
          value={picked}
          onChange={(event) => setPicked(event.target.value)}
        >
          <option value="">Bloqué par…</option>
          {candidates.map((key) => (
            <option key={key} value={key}>
              {key}
            </option>
          ))}
        </Select>
        <Button
          className="min-h-11"
          disabled={!picked || save.feedback.pending}
          onClick={() => {
            save.run(withBlocker(current, picked))
            setPicked('')
          }}
        >
          Ajouter
        </Button>
      </div>
      <FeedbackLine feedback={save.feedback} />
      <p className="text-[11px] text-ink-faint">Liens locaux : non reportés sur GitHub.</p>
    </section>
  )
}
