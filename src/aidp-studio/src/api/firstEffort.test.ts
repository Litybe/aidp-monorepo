import { describe, expect, it } from 'vitest'
import { firstEffort, type ModelChoice } from './f1queries'

const HYDROGEN: ModelChoice = { id: 'gemini-4-hydrogen', label: 'gemini-4-hydrogen', efforts: ['low', 'medium', 'high'], defaultEffort: 'medium' }

describe('firstEffort', () => {
  it('picks the default effort when the model takes it', () => {
    expect(firstEffort(HYDROGEN)).toBe('medium')
  })

  it('falls back to the first effort, then to none', () => {
    expect(firstEffort({ ...HYDROGEN, defaultEffort: 'ultra' })).toBe('low')
    expect(firstEffort({ id: HYDROGEN.id, label: HYDROGEN.label, efforts: [] })).toBe('')
    expect(firstEffort(undefined)).toBe('')
  })
})
