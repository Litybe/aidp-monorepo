import { describe, expect, it } from 'vitest'
import { testRunSummary } from './testRun'

describe('testRunSummary', () => {
  it('reports success, failures, empty runs and bridge errors', () => {
    expect(testRunSummary({ total: 12, passed: 12, failed: 0 })).toEqual({ text: '12/12 réussis', tone: 'ok' })
    expect(testRunSummary({ total: 12, passed: 10, failed: 2 })).toEqual({ text: '2 échecs sur 12', tone: 'danger' })
    expect(testRunSummary({ total: 0 }).tone).toBe('muted')
    expect(testRunSummary({ error: 'boom' })).toEqual({ text: 'boom', tone: 'danger' })
  })
})
