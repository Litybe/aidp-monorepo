import { describe, expect, it } from 'vitest'
import type { InboxEntry, Ticket } from '../../api/types'
import { groupInbox } from './groups'
import { countByCategory, filterInboxItems, flattenInbox, resolveInboxShortcut } from './queue'

const entry = (over: Partial<InboxEntry>): InboxEntry => ({
  kind: 'flow.human',
  action: 'decide',
  title: 'x',
  at: '2026-11-06T10:00:00Z',
  urgency: 5,
  ...over,
})

const merge = entry({ title: 'Merger PR #84', detail: 'GH-12 / merge_gate', fingerprint: 'f1' })
const decision = entry({ title: 'Valider le plan', detail: 'GH-13 / plan_gate', fingerprint: 'f2' })
const question = entry({ kind: 'gate', action: 'reply', title: 'Autoriser git push', sessionId: 's1' })
const blocked: Ticket = { key: 'GH-14', summary: 'Conflit de merge', status: 'blocked: merge-conflict', githubNumber: 14 }

describe('Inbox queue & filter (C2)', () => {
  it('flattens groups into one queue and counts by filter tab', () => {
    const groups = groupInbox([merge, decision, question], [blocked])
    const items = flattenInbox(groups)
    expect(items.map((i) => i.kind)).toEqual(['question', 'merge', 'decision', 'blocked'])
    expect(countByCategory(items)).toEqual({ all: 4, permissions: 1, pr: 1, blocked: 2 })
    expect(filterInboxItems(items, 'permissions').map((i) => i.kind)).toEqual(['question'])
    expect(filterInboxItems(items, 'pr').map((i) => i.kind)).toEqual(['merge'])
    expect(filterInboxItems(items, 'blocked').map((i) => i.kind)).toEqual(['decision', 'blocked'])
    expect(filterInboxItems(items, 'all')).toHaveLength(4)
  })
})

describe('Inbox shortcuts (A3)', () => {
  it('maps j/k/a/r/Enter and ignores modified keys', () => {
    const plain = (key: string) => ({ key, ctrlKey: false, metaKey: false, altKey: false })
    expect(resolveInboxShortcut(plain('j'))).toBe('next')
    expect(resolveInboxShortcut(plain('k'))).toBe('prev')
    expect(resolveInboxShortcut(plain('a'))).toBe('approve')
    expect(resolveInboxShortcut(plain('r'))).toBe('reject')
    expect(resolveInboxShortcut(plain('Enter'))).toBe('open')
    expect(resolveInboxShortcut(plain('x'))).toBeNull()
    expect(resolveInboxShortcut({ key: 'a', ctrlKey: true, metaKey: false, altKey: false })).toBeNull()
    expect(resolveInboxShortcut({ key: 'r', ctrlKey: false, metaKey: true, altKey: false })).toBeNull()
  })
})
