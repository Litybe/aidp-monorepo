import { act, render, screen } from '@testing-library/react'
import type { ActionFeedback } from '../api/actions'
import { FeedbackLine, SUCCESS_VISIBLE_MS } from './ActionControls'

const idle: ActionFeedback = { pending: false, error: null, code: null, soon: false, done: false }

describe('FeedbackLine', () => {
  it('shows a pending state', () => {
    render(<FeedbackLine feedback={{ ...idle, pending: true }} doneLabel="Étape relancée" />)
    expect(screen.getByText('en cours…')).toBeInTheDocument()
  })

  it('shows the success label for a few seconds only', () => {
    vi.useFakeTimers()
    try {
      render(<FeedbackLine feedback={{ ...idle, done: true }} doneLabel="Étape relancée" />)
      expect(screen.getByText('Étape relancée')).toBeInTheDocument()
      act(() => {
        vi.advanceTimersByTime(SUCCESS_VISIBLE_MS + 1)
      })
      expect(screen.queryByText('Étape relancée')).toBeNull()
    } finally {
      vi.useRealTimers()
    }
  })

  it('keeps the success label past the delay when keepDone is set', () => {
    vi.useFakeTimers()
    try {
      render(<FeedbackLine feedback={{ ...idle, done: true }} doneLabel="Réponse envoyée" keepDone />)
      act(() => {
        vi.advanceTimersByTime(SUCCESS_VISIBLE_MS + 1)
      })
      expect(screen.getByText('Réponse envoyée')).toBeInTheDocument()
    } finally {
      vi.useRealTimers()
    }
  })

  it('shows nothing on success without a label, and keeps an error with its code', () => {
    const { rerender } = render(<FeedbackLine feedback={{ ...idle, done: true }} />)
    expect(screen.queryByRole('status')).toBeNull()
    rerender(<FeedbackLine feedback={{ ...idle, error: 'refusé', code: 'step_running' }} />)
    expect(screen.getByRole('alert')).toHaveTextContent('refusé(step_running)')
  })

  it('words the step refusal codes in French', () => {
    render(<FeedbackLine feedback={{ ...idle, error: 'step is not current', code: 'step_not_current' }} />)
    expect(screen.getByRole('alert')).toHaveTextContent("Cette étape n'est plus l'étape courante du flow.(step_not_current)")
  })
})
