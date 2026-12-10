import { describe, expect, it } from 'vitest'
import type { SessionPr } from '../../api/generated/SessionPr'
import { prTitle, prTone } from './SessionStatus'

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
