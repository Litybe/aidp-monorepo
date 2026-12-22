import { describe, expect, it } from 'vitest'
import type { SessionPr } from '../../api/generated/SessionPr'
import { activityLines, elapsedText, prTitle, prTone, sessionStateView } from './SessionStatus'

const pr: SessionPr = {
  branch: 'b', number: 1, url: null, title: 'T', state: 'open', isDraft: false,
  checks: { verdict: 'passed', failed: [], pending: 0 },
  mergeable: 'mergeable', mergeStateStatus: 'clean', blocked: false, blockedReason: null,
}

describe('prTone', () => {
  it('maps the PR state to a tone', () => {
    expect(prTone(pr)).toBe('ok')
    expect(prTone({ ...pr, isDraft: true })).toBe('muted')
    expect(prTone({ ...pr, checks: { ...pr.checks, verdict: 'pending' } })).toBe('warn')
    expect(prTone({ ...pr, blocked: true })).toBe('danger')
  })
  it('lists failed checks and the reason in the tooltip', () => {
    const t = prTitle({ ...pr, checks: { verdict: 'failed', failed: ['lint'], pending: 0 }, blockedReason: 'x' })
    expect(t).toContain('lint')
    expect(t).toContain('Bloquée : x')
  })
})

describe('activityLines', () => {
  it('formats elapsed time', () => {
    expect(elapsedText(0, 12_000)).toBe('12 s')
    expect(elapsedText(0, 185_000)).toBe('3 min 05 s')
  })
  it('lists sub-agents with age then background runs', () => {
    const lines = activityLines(
      {
        subagents: [{ id: 't', kind: 'task', label: 'Explorer', startedAt: 0, parentId: null, model: null, effort: null, transcriptPath: null }],
        background: [{ runId: 'r', label: 'Lot A', status: 'running', progress: 'dev [build] started' }],
        total: 2,
      },
      5_000,
    )
    expect(lines).toEqual(['Explorer · 5 s', 'Lot A (running) · dev [build] started'])
  })
})

describe('sessionStateView', () => {
  it('gives each of the 9 statuses a distinct non-violet class and expected pulse flag', () => {
    const expected: Array<[string, string, boolean]> = [
      ['waiting_user', 'text-ss-waiting', true],
      ['running', 'text-ss-running', true],
      ['starting', 'text-ss-starting', true],
      ['queued', 'text-ss-queued', false],
      ['cancelling', 'text-ss-cancelling', true],
      ['done', 'text-ss-done', false],
      ['failed', 'text-ss-failed', false],
      ['cancelled', 'text-ss-cancelled', false],
      ['orphaned', 'text-ss-orphaned', false],
    ]
    const classes = expected.map(([status, cls, live]) => {
      const view = sessionStateView(status)
      expect(view.cls).toBe(cls)
      expect(view.cls).not.toContain('violet')
      expect(view.live).toBe(live)
      return view.cls
    })
    expect(new Set(classes).size).toBe(9)
    expect(sessionStateView('waiting_user').pillCls).toContain('bg-ss-waiting')
  })
})
