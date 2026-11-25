import { render, screen } from '@testing-library/react'
import { GateContext } from './GateContext'

describe('GateContext', () => {
  it('shows prompt, issues and escalations', () => {
    render(<GateContext prompt="Valider la spec" context={{ spec_issues: ['A', { title: 'B' }], escalations: [{ decision: 'stop', reason: 'trop risqué' }] }} />)
    expect(screen.getByText('Action à approuver')).toBeInTheDocument()
    expect(screen.getByText('B')).toBeInTheDocument()
    expect(screen.getByText('stop : trop risqué')).toBeInTheDocument()
  })

  it('accepts loose shapes without crashing', () => {
    render(<GateContext outputs={{ escalations: 'needs human' }} context={{ summary: { message: 'ok' } as unknown as string, verdict: { title: 'ko' } as unknown as string, findings: ['F1'] }} />)
    expect(screen.getByText('needs human')).toBeInTheDocument()
    expect(screen.getByText('ok')).toBeInTheDocument()
    expect(screen.getByText('ko')).toBeInTheDocument()
    expect(screen.getByText('F1')).toBeInTheDocument()
  })
})
