import type { Ticket } from '../../api/types'
import { buildBoard, canSendToTest, columnOf, COLUMNS, displayTitle, forceTargetsFor, isBug, kindCounts, NO_FILTERS, routeOf, ticketNumber } from './columns'

describe('displayTitle', () => {
  it.each([
    ['feat(art): buste de Garance', 'buste de Garance'],
    ['fix(combat): reformer le dash', 'reformer le dash'],
    ['chore: nettoyage', 'nettoyage'],
    ['Dash en l’air', 'Dash en l’air'],
    ['RM-1.A4: cadre', 'RM-1.A4: cadre'],
    ['feat(art): ', 'feat(art): '],
  ])('%s', (summary, expected) => {
    expect(displayTitle(summary)).toBe(expected)
  })
})

const t = (over: Partial<Ticket>): Ticket => ({ key: 'GH-1', summary: 'x', status: 'todo', ...over })

describe('columnOf', () => {
  it.each([
    [{ status: 'todo', labels: ['aidp:triage'] }, 'triage'],
    [{ status: 'blocked: needs-refine' }, 'triage'],
    [{ status: 'blocked: ci-failed' }, 'blocked'],
    [{ status: 'todo', labels: ['aidp:blocked'] }, 'blocked'],
    [{ status: 'todo', labels: ['aidp:ready'] }, 'ready'],
    [{ status: 'todo' }, 'ready'],
    [{ status: 'queued', labels: ['aidp:queued'] }, 'queued'],
    [{ status: 'in-progress', labels: ['aidp:in-progress'] }, 'realisation'],
    [{ status: 'in-progress', labels: ['aidp:review'] }, 'review'],
    [{ status: 'in-progress', labels: ['aidp:fixing'] }, 'review'],
    [{ status: 'in-progress', labels: ['aidp:testing'] }, 'test'],
    [{ status: 'in-progress', labels: ['aidp:to-test'] }, 'to-test'],
    [{ status: 'in-progress', phase: 'to-test' }, 'to-test'],
    [{ status: 'in-progress', phase: 'testing' }, 'test'],
    [{ status: 'in-progress', labels: ['aidp:to-test', 'aidp:testing'] }, 'test'],
    [{ status: 'in-progress', labels: ['aidp:to-test', 'aidp:review'] }, 'to-test'],
    [{ status: 'in-review', labels: ['aidp:awaiting-merge'] }, 'merge'],
    [{ status: 'in-review' }, 'merge'],
    [{ status: 'done', labels: ['aidp:done'] }, null],
    [{ status: 'done' }, null],
    [{ status: 'cancelled' }, null],
    [{ status: 'todo', labels: ['aidp:skip'] }, null],
  ] as [Partial<Ticket>, string | null][])('%j goes to %s', (over, column) => {
    expect(columnOf(t(over))).toBe(column)
  })

  it('reads the live phase of the flow before the bare status', () => {
    const flow = (phase: string, status = 'running') => ({
      flowKey: 'GH-1',
      status,
      phase,
      stepId: null,
      iteration: 1,
      startedAt: null,
    })
    expect(columnOf(t({ status: 'in-progress', flowSummary: flow('unity-test') }))).toBe('test')
    expect(columnOf(t({ status: 'in-progress', flowSummary: flow('review') }))).toBe('review')
    expect(columnOf(t({ status: 'in-progress', flowSummary: flow('implement') }))).toBe('realisation')
    expect(columnOf(t({ status: 'in-progress', flowSummary: flow('implement', 'escalated') }))).toBe('blocked')
  })

  it('puts a flow waiting on the merge approval in the merge column', () => {
    const flowSummary = { flowKey: 'GH-1', status: 'waiting_human', phase: null, stepId: 'merge_approval', iteration: 1, startedAt: null }
    expect(columnOf(t({ status: 'in-progress', flowSummary }))).toBe('merge')
  })
})

describe('routeOf and ticketNumber', () => {
  it('prefers the daemon route, else the first matching label, else code', () => {
    expect(routeOf(t({ route: 'map', labels: ['pixelart'] }))).toBe('map')
    expect(routeOf(t({ labels: ['bug', 'pixel:ui'] }))).toBe('art')
    expect(routeOf(t({ labels: ['ldtk'] }))).toBe('map')
    expect(routeOf(t({ labels: ['bible'] }))).toBe('doc')
    expect(routeOf(t({ labels: ['sfx'] }))).toBe('audio')
    expect(routeOf(t({ labels: ['feature'] }))).toBe('code')
  })

  it('numbers by the GitHub number, else the key digits', () => {
    expect(ticketNumber(t({ githubNumber: 214 }))).toBe('#214')
    expect(ticketNumber(t({ key: 'GH-37' }))).toBe('#37')
  })
})

describe('buildBoard', () => {
  const tickets = [
    t({ key: 'GH-1', status: 'todo', route: 'code', milestone: { title: 'M1', dueOn: null }, labels: ['aidp:ready', 'feature'] }),
    t({ key: 'GH-2', status: 'todo', route: 'art', milestone: { title: 'M2', dueOn: null }, labels: ['aidp:ready'] }),
    t({ key: 'GH-3', status: 'done' }),
    t({ key: 'GH-4', status: 'cancelled' }),
  ]

  it('groups by column and hides cancelled tickets', () => {
    const board = buildBoard(tickets)
    expect(board.ready.map((x) => x.key)).toEqual(['GH-1', 'GH-2'])
    expect(Object.values(board).flat().map((x) => x.key)).toEqual(['GH-1', 'GH-2'])
    expect(COLUMNS.map((column) => column.id)).not.toContain('done')
  })

  it('filters by route, milestone and label', () => {
    expect(buildBoard(tickets, { ...NO_FILTERS, route: 'art' }).ready.map((x) => x.key)).toEqual(['GH-2'])
    expect(buildBoard(tickets, { ...NO_FILTERS, milestone: 'M1' }).ready.map((x) => x.key)).toEqual(['GH-1'])
    expect(buildBoard(tickets, { ...NO_FILTERS, label: 'feature' }).ready.map((x) => x.key)).toEqual(['GH-1'])
  })

  it('filters by kind and counts each kind under the other filters', () => {
    const mixed = [
      t({ key: 'GH-1', status: 'todo', route: 'art' }),
      t({ key: 'GH-2', status: 'todo', tags: ['aidp/bug'] }),
      t({ key: 'GH-3', status: 'in-progress', labels: ['bug', 'aidp:in-progress'] }),
      t({ key: 'GH-4', status: 'done', tags: ['aidp/bug'] }),
    ]
    const keys = (board: ReturnType<typeof buildBoard>) => Object.values(board).flat().map((x) => x.key)
    expect(keys(buildBoard(mixed, { ...NO_FILTERS, kind: 'bug' }))).toEqual(['GH-2', 'GH-3'])
    expect(keys(buildBoard(mixed, { ...NO_FILTERS, kind: 'dev' }))).toEqual(['GH-1'])
    expect(kindCounts(mixed)).toEqual({ all: 3, dev: 1, bug: 2 })
    expect(kindCounts(mixed, { ...NO_FILTERS, kind: 'dev', route: 'art' })).toEqual({ all: 1, dev: 1, bug: 0 })
  })
})

describe('test lane', () => {
  it('places « À tester » between Revue and Test Unity', () => {
    const ids = COLUMNS.map((column) => column.id)
    expect(ids.indexOf('to-test')).toBe(ids.indexOf('review') + 1)
    expect(ids.indexOf('test')).toBe(ids.indexOf('to-test') + 1)
  })

  it('offers « Envoyer en test » only on a finished review', () => {
    const flow = (status: string) => ({ flowKey: 'GH-1', status, phase: 'review', stepId: null, iteration: 1, startedAt: null })
    const review = { status: 'in-progress', labels: ['aidp:review'] }
    expect(canSendToTest(t({ ...review, flowSummary: flow('done') }))).toBe(true)
    expect(canSendToTest(t({ ...review, flowSummary: flow('running') }))).toBe(false)
    expect(canSendToTest(t({ status: 'in-progress', labels: ['aidp:to-test'], flowSummary: flow('done') }))).toBe(false)
  })
})

describe('forceTargetsFor', () => {
  it('offers every column but the one of the ticket', () => {
    const toTest: Ticket = { key: 'GH-3', summary: 'x', status: 'in-progress', labels: ['aidp:to-test'] }
    const ids = forceTargetsFor(toTest).map((target) => target.id)
    expect(ids).toEqual(['ready', 'review', 'testing', 'merge', 'blocked', 'done'])
  })
})

describe('isBug', () => {
  it('reads the aidp/bug tag, the Bug type or the bug label', () => {
    expect(isBug(t({ tags: ['aidp/bug'] }))).toBe(true)
    expect(isBug(t({ type: 'Bug' }))).toBe(true)
    expect(isBug(t({ labels: ['bug'] }))).toBe(true)
    expect(isBug(t({ type: 'Story', labels: ['feature'], tags: [] }))).toBe(false)
    expect(isBug(t({}))).toBe(false)
  })
})
