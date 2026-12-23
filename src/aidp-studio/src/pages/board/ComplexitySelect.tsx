import { Select } from '../../components/ui/Fields'
import { apiPost } from '../../api/http'
import { routes, useApiAction } from '../../api/actions'
import type { Ticket } from '../../api/types'

export const COMPLEXITIES = ['small', 'medium', 'large'] as const
export type Complexity = (typeof COMPLEXITIES)[number]

const LABEL: Record<Complexity, string> = { small: 'Petite', medium: 'Moyenne', large: 'Grande' }
const PREFIX = 'complexity:'

/** The complexity a ticket carries as a `complexity:<size>` label. */
export function complexityOf(ticket: Pick<Ticket, 'labels'>): Complexity | '' {
  const size = ticket.labels?.find((label) => label.startsWith(PREFIX))?.slice(PREFIX.length)
  return COMPLEXITIES.find((known) => known === size) ?? ''
}

/** Picks the complexity of a ticket (`POST /tickets/:key/complexity`); the card and the issue page refresh through the action listener. */
export function ComplexitySelect({ ticket, className = '' }: { ticket: Pick<Ticket, 'key' | 'labels'>; className?: string }) {
  const { run, feedback } = useApiAction((size: Complexity | '') => apiPost(routes.ticketComplexity(ticket.key), { complexity: size || null }))
  return (
    <Select
      aria-label={`Complexité ${ticket.key}`}
      title={feedback.error ?? 'Complexité'}
      disabled={feedback.pending}
      value={complexityOf(ticket)}
      onChange={(event) => run(event.target.value as Complexity | '')}
      onClick={(event) => event.stopPropagation()}
      className={`cursor-pointer rounded-sm border border-line bg-canvas py-0 pl-1.5 pr-6 text-[10.5px] text-ink-muted hover:border-line-strong ${className}`}
    >
      <option value="">Complexité —</option>
      {COMPLEXITIES.map((size) => (
        <option key={size} value={size}>
          {LABEL[size]}
        </option>
      ))}
    </Select>
  )
}
