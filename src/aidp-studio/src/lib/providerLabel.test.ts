import { describe, expect, it } from 'vitest'
import { modelLabel } from './providerLabel'

describe('modelLabel', () => {
  it('returns empty string for missing or blank input', () => {
    expect(modelLabel()).toBe('')
    expect(modelLabel(null)).toBe('')
    expect(modelLabel('   ')).toBe('')
  })

  it('keeps labels that already contain spaces', () => {
    expect(modelLabel('  Gemini 3 Pro  ')).toBe('Gemini 3 Pro')
  })

  it('formats provider-prefixed, suffixed, claude, and hyphenated ids', () => {
    expect(modelLabel('upstage/solar-mini-4-5:free')).toBe('Solar Mini 4.5')
    expect(modelLabel('claude-sonnet-5-5')).toBe('Sonnet 5.5')
    expect(modelLabel('claude-opus-4-6')).toBe('Opus 4.6')
    expect(modelLabel('gemini-helium')).toBe('Gemini Helium')
    expect(modelLabel('gemini-helium-medium')).toBe('Gemini Helium Medium')
    expect(modelLabel('model-4-5-1')).toBe('Model 4.5.1')
  })
})
