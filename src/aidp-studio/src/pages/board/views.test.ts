import type { Ticket } from '../../api/types'
import { NO_FILTERS } from './columns'
import { listTickets, parseFilters, parseSavedViews, parseView, priorityRank, removeView, roadmap, upsertView } from './views'

const t = (key: string, extra: Partial<Ticket> = {}): Ticket => ({ key, summary: `Ticket ${key}`, status: 'todo', ...extra })

describe('views', () => {
  it('falls back on corrupted stored data', () => {
    expect(parseView('nope')).toBe('kanban')
    expect(parseView('roadmap')).toBe('roadmap')
    expect(parseView(JSON.stringify('roadmap'))).toBe('roadmap')
    expect(parseFilters('{oops')).toEqual(NO_FILTERS)
    expect(parseFilters('{"route":"bad","kind":"x","label":3,"query":"a"}')).toEqual({ ...NO_FILTERS, query: 'a' })
    expect(parseSavedViews('42')).toEqual([])
    expect(parseSavedViews(null)).toEqual([])
  })

  it('keeps only valid, unique saved views', () => {
    const raw = JSON.stringify([
      { name: ' Bugs ', view: 'list', filters: { kind: 'bug', route: 'art' } },
      { name: 'Bugs', view: 'kanban' },
      { name: '', view: 'list' },
      { name: 'X', view: 'carte' },
      null,
    ])
    expect(parseSavedViews(raw)).toEqual([{ name: 'Bugs', view: 'list', filters: { ...NO_FILTERS, kind: 'bug', route: 'art' } }])
  })

  it('upserts by name and removes', () => {
    const a = { name: 'A', view: 'list' as const, filters: NO_FILTERS }
    const once = upsertView([], a)
    expect(upsertView(once, { ...a, view: 'roadmap' })).toEqual([{ ...a, view: 'roadmap' }])
    expect(upsertView(once, { ...a, name: '  ' })).toEqual(once)
    expect(removeView(once, 'A')).toEqual([])
  })

  it('sorts the list by priority then number, hiding done tickets', () => {
    const tickets = [t('GH-3', { priority: 'low' }), t('GH-1', { priority: 'High' }), t('GH-2', { status: 'done' }), t('GH-4', { priority: 'P0' })]
    expect(priorityRank('P0')).toBe(0)
    expect(listTickets(tickets, NO_FILTERS, { key: 'priority', dir: 'asc' }).map((x) => x.key)).toEqual(['GH-4', 'GH-1', 'GH-3'])
    expect(listTickets(tickets, NO_FILTERS, { key: 'key', dir: 'desc' }).map((x) => x.key)).toEqual(['GH-4', 'GH-3', 'GH-1'])
  })

  it('groups the roadmap by due date, no milestone last, with progress', () => {
    const late = { title: 'v2', dueOn: '2027-03-01T00:00:00Z' }
    const soon = { title: 'v1', dueOn: '2027-01-01T00:00:00Z' }
    const groups = roadmap(
      [t('GH-1', { milestone: late }), t('GH-2'), t('GH-3', { milestone: soon, status: 'done' }), t('GH-4', { milestone: soon }), t('GH-5', { milestone: soon, status: 'cancelled' })],
      NO_FILTERS,
    )
    expect(groups.map((g) => [g.title, g.done, g.total])).toEqual([['v1', 1, 2], ['v2', 0, 1], [null, 0, 1]])
  })
})
