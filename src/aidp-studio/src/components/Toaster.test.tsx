import { act, fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { dismissToast, showToast, useToasts } from '../lib/toast'
import { Toaster } from './Toaster'

function clearToasts() {
  const ids: number[] = []
  function Probe() {
    for (const t of useToasts()) ids.push(t.id)
    return null
  }
  const { unmount } = render(<Probe />)
  unmount()
  for (const id of ids) dismissToast(id)
}

describe('Toaster (A1)', () => {
  it('shows Annuler button only for undoable toasts and invokes undo on click', () => {
    clearToasts()
    const undo = vi.fn()
    render(<Toaster />)
    act(() => {
      showToast('Action simple')
      showToast('Pause du flow GH-12', { undo })
    })
    expect(screen.getByText('Action simple')).toBeInTheDocument()
    expect(screen.getByText('Pause du flow GH-12')).toBeInTheDocument()
    const buttons = screen.getAllByRole('button', { name: /Annuler/i })
    expect(buttons).toHaveLength(1)
    fireEvent.click(buttons[0]!)
    expect(undo).toHaveBeenCalledTimes(1)
    expect(screen.queryByText('Pause du flow GH-12')).not.toBeInTheDocument()
    expect(screen.getByText('Action simple')).toBeInTheDocument()
  })
})
