import { describe, expect, it } from 'vitest'
import { flowPillOf } from './TicketCard'

describe('flowPillOf', () => {
  it('shows a running step waiting for its answer as "attend ta réponse"', () => {
    expect(flowPillOf('running', 'agent-question')).toEqual({ label: 'attend ta réponse', tone: 'warn' })
  })

  it('keeps the status pill otherwise', () => {
    expect(flowPillOf('running', null)?.label).toBe('en cours')
    expect(flowPillOf('waiting_human', 'agent-question')?.label).toBe('décision attendue')
  })
})
