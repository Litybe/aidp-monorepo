import { QueryClientProvider } from '@tanstack/react-query'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import type { AskQuestion } from '../../api/types'
import { mockApi, testQueryClient } from '../../test/harness'
import { QuestionForm } from './SessionPanel'

const renderForm = (questions: AskQuestion[]) =>
  render(
    <QueryClientProvider client={testQueryClient()}>
      <QuestionForm sessionId="s1" questions={questions} />
    </QueryClientProvider>,
  )

const THREE: AskQuestion[] = [
  { question: 'Que fait un clic sur un lien ?', header: 'Clic lien', options: [{ label: 'Navigateur' }, { label: 'Chrome' }] },
  { question: 'Construire la WebView ?', header: 'WebView', options: [{ label: 'Oui' }, { label: 'Non' }] },
  { question: 'Quelles cartes ?', header: 'Cartes', multiSelect: true, options: [{ label: 'Prefab' }, { label: 'Light' }] },
]

const legend = () => screen.getByRole('group', { name: /\?$/ }).querySelector('legend')?.textContent
const counter = () => screen.getByText(/^Question \d\/\d$/).textContent

describe('QuestionForm', () => {
  it('lets long questions and options wrap instead of overflowing', () => {
    const long = 'Un libellé très long '.repeat(8)
    renderForm([{ question: long, header: 'h', multiSelect: false, options: [{ label: long, description: '' }] }])
    const option = screen.getByRole('button', { name: long.trim() })
    expect(option.className).toContain('whitespace-normal')
    expect(option.className).toContain('max-w-full')
    expect(option.className).not.toMatch(/(^|\s)whitespace-nowrap/)
    expect(screen.getByRole('button', { name: 'Répondre' })).toBeInTheDocument()
  })

  it('keeps a single question as it was: no counter, no arrows', () => {
    renderForm([{ question: 'Quel style ?', options: [{ label: 'Pixel' }] }])
    expect(screen.queryByText(/^Question \d/)).toBeNull()
    expect(screen.queryByRole('button', { name: 'Question suivante' })).toBeNull()
  })

  it('shows several questions one at a time, with arrows disabled at the ends', () => {
    renderForm(THREE)
    expect(counter()).toBe('Question 1/3')
    expect(legend()).toBe('Que fait un clic sur un lien ?')
    expect(screen.queryByText('Construire la WebView ?')).toBeNull()
    expect(screen.getByRole('button', { name: 'Question précédente' })).toBeDisabled()
    fireEvent.click(screen.getByRole('button', { name: 'Question suivante' }))
    expect(counter()).toBe('Question 2/3')
    expect(legend()).toBe('Construire la WebView ?')
    fireEvent.click(screen.getByRole('button', { name: 'Question suivante' }))
    expect(screen.getByRole('button', { name: 'Question suivante' })).toBeDisabled()
    fireEvent.click(screen.getByRole('button', { name: 'Question précédente' }))
    expect(counter()).toBe('Question 2/3')
  })

  it('jumps to a question from its chip, and ticks the chips answered', () => {
    renderForm(THREE)
    const chips = screen.getAllByRole('button', { name: /^Question \d : / })
    expect(chips.map((chip) => chip.textContent)).toEqual(['Clic lien', 'WebView', 'Cartes'])
    expect(chips[0]).toHaveAttribute('aria-current', 'step')
    fireEvent.click(screen.getByRole('button', { name: 'Question 3 : Cartes' }))
    expect(legend()).toBe('Quelles cartes ?')
    fireEvent.click(screen.getByRole('button', { name: 'Prefab' }))
    expect(screen.getByRole('button', { name: 'Question 3 : Cartes (répondue)' }).textContent).toBe('✓ Cartes')
    expect(screen.getByText('2 sans réponse')).toBeInTheDocument()
  })

  it('moves with the arrow keys, except while typing an answer', () => {
    renderForm(THREE)
    fireEvent.keyDown(screen.getByRole('button', { name: 'Navigateur' }), { key: 'ArrowRight' })
    expect(counter()).toBe('Question 2/3')
    fireEvent.keyDown(screen.getByLabelText('Réponse : Construire la WebView ?'), { key: 'ArrowRight' })
    expect(counter()).toBe('Question 2/3')
    fireEvent.keyDown(screen.getByRole('button', { name: 'Oui' }), { key: 'ArrowLeft' })
    expect(counter()).toBe('Question 1/3')
  })

  it('moves on to the next unanswered question after a single choice, never after a multiple one', () => {
    renderForm(THREE)
    fireEvent.click(screen.getByRole('button', { name: 'Question 2 : WebView' }))
    fireEvent.click(screen.getByRole('button', { name: 'Oui' }))
    expect(legend()).toBe('Quelles cartes ?')
    fireEvent.click(screen.getByRole('button', { name: 'Light' }))
    expect(legend()).toBe('Quelles cartes ?')
    fireEvent.click(screen.getByRole('button', { name: 'Question 1 : Clic lien' }))
    fireEvent.click(screen.getByRole('button', { name: 'Chrome' }))
    // Every question has an answer now: the form stays where it is.
    expect(legend()).toBe('Que fait un clic sur un lien ?')
    expect(screen.queryByText(/sans réponse/)).toBeNull()
  })

  it('sends every answer at once, in the same body as before', async () => {
    const calls = mockApi({ 'POST /sessions/s1/reply': { body: { ok: true } } })
    renderForm(THREE)
    const submit = screen.getByRole('button', { name: 'Répondre' })
    fireEvent.click(screen.getByRole('button', { name: 'Navigateur' }))
    fireEvent.click(screen.getByRole('button', { name: 'Non' }))
    expect(submit).toBeDisabled()
    fireEvent.click(screen.getByRole('button', { name: 'Prefab' }))
    fireEvent.click(screen.getByRole('button', { name: 'Light' }))
    expect(submit).toBeEnabled()
    fireEvent.click(submit)
    await waitFor(() => expect(calls.filter((call) => call.method === 'POST')).toHaveLength(1))
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({
      answers: {
        'Que fait un clic sur un lien ?': { answer: 'Navigateur' },
        'Construire la WebView ?': { answer: 'Non' },
        'Quelles cartes ?': { answer: 'Prefab, Light' },
      },
    })
  })

  it('sends toolUseId, locks after success and resets for a new question key', async () => {
    const calls = mockApi({ 'POST /sessions/s1/reply': { body: { ok: true } } })
    const client = testQueryClient()
    const { rerender } = render(
      <QueryClientProvider client={client}>
        <QuestionForm key="q1" sessionId="s1" toolUseId="q1" questions={[{ question: 'Style ?', options: [{ label: 'Pixel' }] }]} />
      </QueryClientProvider>,
    )
    fireEvent.click(screen.getByRole('button', { name: 'Pixel' }))
    fireEvent.click(screen.getByRole('button', { name: 'Répondre' }))
    await screen.findByText('Réponse envoyée')
    expect(screen.getByRole('button', { name: 'Répondre' })).toBeDisabled()
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({
      answers: { 'Style ?': { answer: 'Pixel' } },
      toolUseId: 'q1',
    })
    rerender(
      <QueryClientProvider client={client}>
        <QuestionForm key="q2" sessionId="s1" toolUseId="q2" questions={[{ question: 'Mode ?', options: [{ label: 'Fast' }] }]} />
      </QueryClientProvider>,
    )
    expect(screen.queryByText('Réponse envoyée')).toBeNull()
    expect(screen.getByLabelText('Réponse : Mode ?')).toHaveValue('')
  })

  it('reloads the session query when the daemon refuses a stale question', async () => {
    mockApi({
      'POST /sessions/s1/reply': { status: 400, body: { error: 'Reply question identity does not match the pending question' } },
    })
    const client = testQueryClient()
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    render(
      <QueryClientProvider client={client}>
        <QuestionForm key="q1" sessionId="s1" toolUseId="q1" questions={[{ question: 'Style ?', options: [{ label: 'Pixel' }] }]} />
      </QueryClientProvider>,
    )
    fireEvent.click(screen.getByRole('button', { name: 'Pixel' }))
    fireEvent.click(screen.getByRole('button', { name: 'Répondre' }))
    await waitFor(() => expect(invalidate).toHaveBeenCalledWith({ queryKey: ['sessions', 'one', 's1'] }))
  })
})
