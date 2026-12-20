import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import { QuestionForm } from './SessionPanel'

describe('QuestionForm', () => {
  it('lets long questions and options wrap instead of overflowing', () => {
    const long = 'Un libellé très long '.repeat(8)
    render(
      <QueryClientProvider client={new QueryClient()}>
        <QuestionForm sessionId="s1" questions={[{ question: long, header: 'h', multiSelect: false, options: [{ label: long, description: '' }] }]} />
      </QueryClientProvider>,
    )
    const option = screen.getByRole('button', { name: long.trim() })
    expect(option.className).toContain('whitespace-normal')
    expect(option.className).toContain('max-w-full')
    expect(option.className).not.toMatch(/(^|\s)whitespace-nowrap/)
    expect(screen.getByRole('button', { name: 'Répondre' })).toBeInTheDocument()
  })
})
