import type { Ticket } from '../../api/types'
import { buildItems, matches, MAX_TICKETS } from './items'

const ticket = (n: number, summary: string): Ticket => ({ key: `GH-${n}`, summary, status: 'todo', githubNumber: n })

describe('palette items', () => {
  it('ignores case and accents when matching', () => {
    expect(matches('reglages', 'Réglages')).toBe(true)
    expect(matches('BOARD', 'Board')).toBe(true)
    expect(matches('dash air', '#12 Dash en l’air')).toBe(true)
    expect(matches('unity', 'Budget')).toBe(false)
  })

  it('lists every page and action without a query, and no ticket', () => {
    const items = buildItems('', [ticket(12, 'Dash')], false)
    expect(items.filter((item) => item.kind === 'page')).toHaveLength(11)
    expect(items.filter((item) => item.kind === 'action').map((item) => item.label)).toEqual([
      'Nouveau run…',
      'Synchroniser GitHub',
      'Mettre le dispatcher en pause',
      'Passer en thème clair',
    ])
    expect(items.filter((item) => item.kind === 'ticket')).toHaveLength(0)
  })

  it('finds a ticket by number prefix or by words of its title, capped', () => {
    const tickets = [ticket(12, 'Dash en l’air'), ticket(120, 'Sprite du héros'), ticket(7, 'Salle du boss')]
    expect(buildItems('#12', tickets, false).filter((item) => item.kind === 'ticket').map((item) => item.hint)).toEqual(['#12', '#120'])
    expect(buildItems('boss', tickets, false).filter((item) => item.kind === 'ticket').map((item) => item.hint)).toEqual(['#7'])
    const many = Array.from({ length: MAX_TICKETS + 5 }, (_, index) => ticket(index, `Carte ${index}`))
    expect(buildItems('carte', many, false).filter((item) => item.kind === 'ticket')).toHaveLength(MAX_TICKETS)
  })

  it('includes active sessions and worktrees in the palette and filters them by label or hint (B1)', () => {
    const sessions = [{ id: 's1', title: 'Saut mural du héros', hint: 'Claude · 12 min' }]
    const worktrees = [{ key: 'GH-412', branch: 'feat/412-wall-jump', path: 'D:/AIDP/.worktrees/412' }]
    const all = buildItems('', [], false, 'dark', sessions, worktrees)
    expect(all.some((item) => item.kind === 'session' && item.sessionId === 's1')).toBe(true)
    expect(all.some((item) => item.kind === 'worktree' && item.ticketKey === 'GH-412')).toBe(true)
    expect(buildItems('wall-jump', [], false, 'dark', sessions, worktrees).map((i) => i.id)).toEqual(['search-sessions:query', 'worktree:GH-412'])
    expect(buildItems('saut mural', [], false, 'dark', sessions, worktrees).map((i) => i.id)).toEqual(['search-sessions:query', 'session:s1'])
  })
})
