import { describe, expect, it } from 'vitest'
import { minRemaining, percentLabel, resetIn, usageLabel, type ProviderQuota } from './quotas'

const quota = (fractions: (number | null)[]): ProviderQuota => ({
  provider: 'agy', runner: 'antigravity', usage: null, error: null, fetchedAt: '',
  groups: [{ name: 'g', windows: fractions.map((remainingFraction, i) => ({ id: `${i}`, label: '', window: '5h', remainingFraction, resetAt: null })) }],
})

describe('quotas', () => {
  it('takes the lowest known remaining fraction', () => {
    expect(minRemaining(quota([0.9, null, 0.4]))).toBe(0.4)
    expect(minRemaining(quota([null]))).toBeNull()
    expect(minRemaining(undefined)).toBeNull()
  })
  it('formats', () => {
    expect(percentLabel(0.874)).toBe('87 %')
    expect(resetIn(null, 0)).toBe('reset inconnu')
    expect(resetIn('2026-12-02T13:00:00Z', Date.parse('2026-12-02T10:00:00Z'))).toBe('reset dans 3 h 00')
    expect(usageLabel({ period: '2026-12', requests: 152, tokens: 104_000_000, requestCap: null, tokenCap: null })).toContain('104 M tokens ce mois')
  })
})
