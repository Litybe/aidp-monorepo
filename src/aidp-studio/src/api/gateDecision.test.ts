import { describe, expect, it } from 'vitest'
import { gateDecision, stepChoices, takesVerdict } from './actions'

describe('gateDecision', () => {
  it('answers an ok / ko step through verdict', () => {
    expect(gateDecision('GH-543', 'fix_approval', true, ['ok', 'ko'])).toEqual({
      path: '/flows/GH-543/steps/fix_approval/verdict',
      body: { ok: true },
    })
    expect(gateDecision('GH-543', 'fix_approval', false, ['ok', 'ko'])).toEqual({
      path: '/flows/GH-543/steps/fix_approval/verdict',
      body: { ok: false },
    })
  })

  it('answers any other step through approve / reject', () => {
    expect(gateDecision('GH-1', 'merge_approval', true, ['approve'])).toEqual({ path: '/flows/GH-1/steps/merge_approval/approve' })
    expect(gateDecision('GH-1', 'gate', false, undefined)).toEqual({ path: '/flows/GH-1/steps/gate/reject' })
  })
})

describe('takesVerdict / stepChoices', () => {
  it('needs both ok and ko', () => {
    expect(takesVerdict(['ok', 'ko'])).toBe(true)
    expect(takesVerdict(['ok'])).toBe(false)
    expect(takesVerdict(null)).toBe(false)
  })

  it('reads the latest inbox item of the step', () => {
    const inbox = [
      { step: 'fix_approval', choices: ['approve'] },
      { step: 'other', choices: ['x'] },
      { step: 'fix_approval', choices: ['ok', 'ko'] },
    ]
    expect(stepChoices(inbox, 'fix_approval')).toEqual(['ok', 'ko'])
    expect(stepChoices(undefined, 'fix_approval')).toBeUndefined()
  })
})
