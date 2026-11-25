import { render, screen } from '@testing-library/react'
import { GateContext } from './GateContext'

describe('GateContext', () => {
  it('shows prompt, issues and escalations', () => {
    render(<GateContext prompt="Valider la spec" context={{ spec_issues: ['A', { title: 'B' }], escalations: [{ decision: 'stop', reason: 'trop risqué' }] }} />)
    expect(screen.getByText('Action à approuver')).toBeInTheDocument()
    expect(screen.getByText('B')).toBeInTheDocument()
    expect(screen.getByText('Escalade: trop risqué (stop)')).toBeInTheDocument()
  })
})
