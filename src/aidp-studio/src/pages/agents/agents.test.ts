import { describe, expect, it } from 'vitest'
import { ENDED_WINDOW_MS, groupOf, isVisible, rank } from './agents'

describe('agents', () => {
  it('groups by liveness', () => {
    expect(['awaiting', 'stuck', 'silent'].map((l) => groupOf(l as never))).toEqual(['needs', 'needs', 'needs'])
    expect(['working', 'queued'].map((l) => groupOf(l as never))).toEqual(['quiet', 'quiet'])
    expect(['done', 'failed', 'unknown'].map((l) => groupOf(l as never))).toEqual(['ended', 'ended', 'ended'])
  })

  it('ranks needs-you first, ended last', () => {
    const order = ['done', 'queued', 'working', 'silent', 'stuck', 'awaiting'] as const
    expect([...order].sort((a, b) => rank(a) - rank(b))).toEqual(['awaiting', 'stuck', 'silent', 'working', 'queued', 'done'])
  })

  it('shows live and queued, and ended within 30 min', () => {
    const end = '2026-11-14T10:00:00Z'
    const t = Date.parse(end)
    expect(isVisible({ status: 'running' }, t)).toBe(true)
    expect(isVisible({ status: 'queued' }, t)).toBe(true)
    expect(isVisible({ status: 'done', endedAt: end }, t + ENDED_WINDOW_MS)).toBe(true)
    expect(isVisible({ status: 'done', endedAt: end }, t + ENDED_WINDOW_MS + 1)).toBe(false)
    expect(isVisible({ status: 'failed' }, t)).toBe(false)
  })
})
