import { describe, expect, it } from 'vitest'
import type { Ticket } from '../../api/types'
import { linkCandidates, localLinks, openBlockerCount, withBlocker, withoutBlocker } from './ticketLinks'

const t = (over: Partial<Ticket>): Ticket => ({ key: 'LOC-1', summary: 'x', status: 'todo', ...over })

describe('openBlockerCount', () => {
  it('counts only the open blockers', () => {
    const ticket = t({
      blockedBy: [
        { key: 'LOC-2', state: 'open' },
        { key: 'GH-3', state: 'closed' },
      ],
    })
    expect(openBlockerCount(ticket)).toBe(1)
    expect(openBlockerCount(t({}))).toBe(0)
  })
})

describe('local links', () => {
  it('reads, adds and removes a blocker without duplicates', () => {
    const base = localLinks(t({ links: { blockedBy: ['LOC-2'] } }))
    expect(base).toEqual({ parent: null, blockedBy: ['LOC-2'] })
    expect(withBlocker(base, 'LOC-2')).toBe(base)
    expect(withBlocker(base, 'LOC-3').blockedBy).toEqual(['LOC-2', 'LOC-3'])
    expect(withoutBlocker(base, 'LOC-2').blockedBy).toEqual([])
  })
  it('offers neither the ticket itself nor its current blockers', () => {
    const ticket = t({ links: { blockedBy: ['LOC-2'] } })
    const all = [ticket, t({ key: 'LOC-2' }), t({ key: 'LOC-3' })]
    expect(linkCandidates(ticket, all)).toEqual(['LOC-3'])
  })
})
