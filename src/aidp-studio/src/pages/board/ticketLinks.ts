import type { Ticket, TicketLinksBody } from '../../api/types'

/** Blockers of `ticket` that are still open: they hold its dispatch back. */
export function openBlockerCount(ticket: Ticket): number {
  return (ticket.blockedBy ?? []).filter((blocker) => blocker.state !== 'closed').length
}

/** The local links of `ticket`, the body `PUT /tickets/:key/links` replaces. */
export function localLinks(ticket: Ticket): TicketLinksBody {
  return { parent: ticket.links?.parent ?? null, blockedBy: [...(ticket.links?.blockedBy ?? [])] }
}

export function withBlocker(links: TicketLinksBody, key: string): TicketLinksBody {
  return links.blockedBy.includes(key) ? links : { ...links, blockedBy: [...links.blockedBy, key] }
}

export function withoutBlocker(links: TicketLinksBody, key: string): TicketLinksBody {
  return { ...links, blockedBy: links.blockedBy.filter((blocker) => blocker !== key) }
}

/** Keys a ticket can still be linked to: every other ticket, minus the ones already blocking it. */
export function linkCandidates(ticket: Ticket, all: readonly Ticket[]): string[] {
  const taken = new Set(localLinks(ticket).blockedBy)
  return all.filter((other) => other.key !== ticket.key && !taken.has(other.key)).map((other) => other.key)
}
