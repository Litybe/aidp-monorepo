import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { SessionSidePanel } from './SessionSidePanel'

describe('SessionSidePanel tabs', () => {
  const base = { git: undefined, activity: undefined, now: 0, lines: [], files: [], sessionId: 's1' }
  it('switches tabs and says why the terminal is unavailable outside Desk', () => {
    const onTab = vi.fn()
    const { rerender } = render(<SessionSidePanel {...base} tab="details" onTab={onTab} />)
    fireEvent.click(screen.getByRole('tab', { name: 'Terminal' }))
    expect(onTab).toHaveBeenCalledWith('terminal')
    rerender(<SessionSidePanel {...base} tab="terminal" onTab={onTab} cwd="C:/p" />)
    expect(screen.getByText(/uniquement|que dans l'application AIDP Desk/)).toBeInTheDocument()
  })
  it('shows the address bar of the browser tab with Google by default', () => {
    render(<SessionSidePanel {...base} tab="browser" onTab={() => {}} />)
    expect(screen.getByLabelText('Adresse')).toHaveValue('https://www.google.com')
  })
})
