import { QueryClientProvider } from '@tanstack/react-query'
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import type { AskQuestion } from '../../api/types'
import { mockApi, testQueryClient } from '../../test/harness'
import { parseOptionLabel, QuestionForm, type QuestionFormProps } from './QuestionForm'

const renderForm = (questions: AskQuestion[], extra: Partial<QuestionFormProps> = {}) =>
  render(
    <QueryClientProvider client={testQueryClient()}>
      <QuestionForm sessionId="s1" questions={questions} {...extra} />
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
  afterEach(() => {
    vi.useRealTimers()
  })

  it('lets long questions and options wrap instead of overflowing', () => {
    const long = 'Un libellé très long '.repeat(8)
    renderForm([{ question: long, header: 'h', multiSelect: false, options: [{ label: long, description: '' }] }])
    const option = screen.getByRole('button', { name: long.trim() })
    expect(option.className).toContain('whitespace-normal')
    expect(option.className).toContain('max-w-full')
    expect(option.className).not.toMatch(/(^|\s)whitespace-nowrap/)
    expect(screen.getByRole('button', { name: 'Répondre' })).toBeInTheDocument()
  })

  it('keeps a single question without counter or step arrows', () => {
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

  it('jumps to a question from its chip, ticks answered chips and updates summary tooltip', () => {
    renderForm(THREE)
    const chips = screen.getAllByRole('button', { name: /^Question \d : / })
    expect(chips.map((chip) => chip.getAttribute('aria-label'))).toEqual([
      'Question 1 : Clic lien',
      'Question 2 : WebView',
      'Question 3 : Cartes',
    ])
    expect(chips[0]).toHaveAttribute('aria-current', 'step')
    expect(chips[2]).toHaveAttribute('title', 'Quelles cartes ?')
    fireEvent.click(screen.getByRole('button', { name: 'Question 3 : Cartes' }))
    expect(legend()).toBe('Quelles cartes ?')
    fireEvent.click(screen.getByRole('button', { name: 'Prefab' }))
    const doneChip = screen.getByRole('button', { name: 'Question 3 : Cartes (répondue)' })
    expect(doneChip).toHaveAttribute('title', 'Quelles cartes ? → Prefab')
    expect(doneChip.querySelector('svg')).not.toBeNull()
    expect(screen.getByText('2 sans réponse')).toBeInTheDocument()
  })

  it('moves with arrow keys, picks with 1-9 and submits with Ctrl+Enter, except while typing', async () => {
    const calls = mockApi({ 'POST /sessions/s1/reply': { body: { ok: true } } })
    renderForm(THREE)
    const firstOpt = screen.getByRole('button', { name: 'Navigateur' })
    firstOpt.focus()
    fireEvent.keyDown(firstOpt, { key: 'ArrowRight' })
    expect(counter()).toBe('Question 2/3')
    // Focus stays inside the new fieldset after ArrowRight, so subsequent keyboard shortcuts keep working
    expect(document.activeElement?.tagName).toBe('FIELDSET')
    const input = screen.getByLabelText('Réponse : Construire la WebView ?')
    fireEvent.keyDown(input, { key: 'ArrowRight' })
    fireEvent.keyDown(input, { key: '1' })
    expect(counter()).toBe('Question 2/3')
    expect(screen.getByRole('button', { name: 'Oui' })).toHaveAttribute('aria-pressed', 'false')
    fireEvent.keyDown(document.activeElement as Element, { key: 'ArrowLeft' })
    expect(counter()).toBe('Question 1/3')
    // Digit 2 picks Chrome (even with Shift, as on AZERTY top row)
    fireEvent.keyDown(screen.getByRole('button', { name: 'Navigateur' }), { key: '2', shiftKey: true })
    expect(screen.getByRole('button', { name: 'Chrome' })).toHaveAttribute('aria-pressed', 'true')
    fireEvent.click(screen.getByRole('button', { name: 'Question 2 : WebView' }))
    fireEvent.keyDown(screen.getByRole('button', { name: 'Oui' }), { key: '1' })
    fireEvent.click(screen.getByRole('button', { name: 'Question 3 : Cartes' }))
    fireEvent.keyDown(screen.getByRole('button', { name: 'Prefab' }), { key: '1' })
    // Ctrl+Enter submits even from the free-text input once all questions are answered
    fireEvent.keyDown(screen.getByLabelText('Réponse : Quelles cartes ?'), { key: 'Enter', ctrlKey: true })
    await waitFor(() => expect(calls.filter((call) => call.method === 'POST')).toHaveLength(1))
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({
      answers: {
        'Que fait un clic sur un lien ?': { answer: 'Chrome' },
        'Construire la WebView ?': { answer: 'Oui' },
        'Quelles cartes ?': { answer: 'Prefab' },
      },
    })
  })

  it('holds 240 ms after a single choice before advancing to the next unanswered question, never after multi-select', () => {
    vi.useFakeTimers()
    renderForm(THREE)
    fireEvent.click(screen.getByRole('button', { name: 'Question 2 : WebView' }))
    fireEvent.click(screen.getByRole('button', { name: 'Oui' }))
    // Immediately after click, stays on Q2 with Oui visibly checked
    expect(legend()).toBe('Construire la WebView ?')
    expect(screen.getByRole('button', { name: 'Oui' })).toHaveAttribute('aria-pressed', 'true')
    act(() => {
      vi.advanceTimersByTime(240)
    })
    expect(legend()).toBe('Quelles cartes ?')
    fireEvent.click(screen.getByRole('button', { name: 'Light' }))
    act(() => {
      vi.advanceTimersByTime(300)
    })
    expect(legend()).toBe('Quelles cartes ?')
    fireEvent.click(screen.getByRole('button', { name: 'Question 1 : Clic lien' }))
    fireEvent.click(screen.getByRole('button', { name: 'Chrome' }))
    act(() => {
      vi.advanceTimersByTime(300)
    })
    // Every question has an answer now: the form stays where it is.
    expect(legend()).toBe('Que fait un clic sur un lien ?')
    expect(screen.queryByText(/sans réponse/)).toBeNull()
  })

  it('toggles multi-select options containing ", " cleanly while keeping free-text separate', async () => {
    const calls = mockApi({ 'POST /sessions/s1/reply': { body: { ok: true } } })
    const commaLabel = 'Persistance par salle, sauvegardée dans le profil'
    renderForm([
      {
        question: 'Quels comportements ?',
        multiSelect: true,
        options: [
          { label: commaLabel, description: 'Mémorise les lanternes' },
          { label: 'Scintillement discret' },
        ],
      },
    ])
    const commaBtn = screen.getByRole('button', { name: /Persistance par salle/ })
    const secondBtn = screen.getByRole('button', { name: 'Scintillement discret' })
    const freeInput = screen.getByLabelText('Réponse : Quels comportements ?')

    fireEvent.click(commaBtn)
    expect(commaBtn).toHaveAttribute('aria-pressed', 'true')
    expect(freeInput).toHaveValue('')
    expect(screen.getByText('Plusieurs choix · 1 cochée')).toBeInTheDocument()

    // Rapid back-to-back clicks in one tick must not drop the earlier selection
    fireEvent.click(commaBtn)
    act(() => {
      commaBtn.click()
      secondBtn.click()
    })
    expect(commaBtn).toHaveAttribute('aria-pressed', 'true')
    expect(secondBtn).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByText('Plusieurs choix · 2 cochées')).toBeInTheDocument()

    // Unchecking the comma option works and leaves the second option checked
    fireEvent.click(commaBtn)
    expect(commaBtn).toHaveAttribute('aria-pressed', 'false')
    expect(secondBtn).toHaveAttribute('aria-pressed', 'true')

    // Re-check comma option and add a free-text precision
    fireEvent.click(commaBtn)
    fireEvent.change(freeInput, { target: { value: 'grottes uniquement' } })
    expect(freeInput).toHaveValue('grottes uniquement')

    fireEvent.click(screen.getByRole('button', { name: 'Répondre' }))
    await waitFor(() => expect(calls.filter((call) => call.method === 'POST')).toHaveLength(1))
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({
      answers: {
        'Quels comportements ?': { answer: `Scintillement discret, ${commaLabel}, grottes uniquement` },
      },
    })
  })

  it('renders option descriptions and a Recommandé badge while submitting the raw label', async () => {
    const calls = mockApi({ 'POST /sessions/s1/reply': { body: { ok: true } } })
    expect(parseOptionLabel('Halo 2D (Recommended)')).toEqual({ text: 'Halo 2D', recommended: true })
    expect(parseOptionLabel('Sprite 4 étapes')).toEqual({ text: 'Sprite 4 étapes', recommended: false })
    renderForm([
      {
        question: 'Quel rendu ?',
        options: [
          { label: 'Halo 2D (Recommended)', description: 'Respecte la palette 32 couleurs.' },
          { label: 'URP 2D' },
        ],
      },
    ])
    expect(screen.getByText('Recommandé')).toBeInTheDocument()
    expect(screen.getByText('Respecte la palette 32 couleurs.')).toBeInTheDocument()
    expect(screen.queryByText(/\(Recommended\)/)).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: /Halo 2D/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Répondre' }))
    await waitFor(() => expect(calls.filter((call) => call.method === 'POST')).toHaveLength(1))
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({
      answers: { 'Quel rendu ?': { answer: 'Halo 2D (Recommended)' } },
    })
  })

  it('sends every answer at once, in the same body as before', async () => {
    const calls = mockApi({ 'POST /sessions/s1/reply': { body: { ok: true } } })
    renderForm(THREE)
    const submit = screen.getByRole('button', { name: 'Répondre' })
    fireEvent.click(screen.getByRole('button', { name: 'Navigateur' }))
    fireEvent.click(screen.getByRole('button', { name: 'Question 2 : WebView' }))
    fireEvent.click(screen.getByRole('button', { name: 'Non' }))
    expect(submit).toBeDisabled()
    fireEvent.click(screen.getByRole('button', { name: 'Question 3 : Cartes' }))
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

  it('collapses and reopens on desktop without losing selections, and resets when toolUseId changes', () => {
    const client = testQueryClient()
    const { rerender } = render(
      <QueryClientProvider client={client}>
        <QuestionForm sessionId="s1" toolUseId="q1" questions={THREE} collapsible />
      </QueryClientProvider>,
    )
    fireEvent.click(screen.getByRole('button', { name: 'Question 3 : Cartes' }))
    fireEvent.click(screen.getByRole('button', { name: 'Prefab' }))
    fireEvent.change(screen.getByLabelText('Réponse : Quelles cartes ?'), { target: { value: 'note' } })

    // Collapse via Escape
    fireEvent.keyDown(window, { key: 'Escape' })
    const bar = screen.getByRole('button', { name: /Question en attente.*1\/3 répondue/ })
    expect(bar).toHaveAttribute('aria-expanded', 'false')
    expect(bar).toHaveFocus()
    expect(screen.queryByRole('button', { name: 'Prefab' })).toBeNull()

    // Reopen preserves selected option, free-text, current step and restores keyboard shortcut focus
    fireEvent.click(bar)
    expect(legend()).toBe('Quelles cartes ?')
    expect(screen.getByRole('button', { name: 'Prefab' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByLabelText('Réponse : Quelles cartes ?')).toHaveValue('note')
    fireEvent.keyDown(document.activeElement as Element, { key: '2' })
    expect(screen.getByRole('button', { name: 'Light' })).toHaveAttribute('aria-pressed', 'true')

    // Collapse via header button, then switch toolUseId without remounting
    fireEvent.click(screen.getByRole('button', { name: 'Rabaisser' }))
    expect(screen.getByRole('button', { name: /Question en attente/ })).toBeInTheDocument()
    rerender(
      <QueryClientProvider client={client}>
        <QuestionForm sessionId="s1" toolUseId="q2" questions={[{ question: 'Mode ?', options: [{ label: 'Fast' }] }]} collapsible />
      </QueryClientProvider>,
    )
    // New toolUseId opens automatically with clean state
    expect(screen.getByRole('button', { name: 'Fast' })).toHaveAttribute('aria-pressed', 'false')
    expect(screen.getByLabelText('Réponse : Mode ?')).toHaveValue('')

    // Switching sessionId without toolUseId also resets state cleanly
    fireEvent.click(screen.getByRole('button', { name: 'Fast' }))
    rerender(
      <QueryClientProvider client={client}>
        <QuestionForm sessionId="s2" questions={[{ question: 'Mode ?', options: [{ label: 'Fast' }] }]} collapsible />
      </QueryClientProvider>,
    )
    expect(screen.getByRole('button', { name: 'Fast' })).toHaveAttribute('aria-pressed', 'false')
  })

  it('limits Escape collapse to the focused form when several docks are mounted', () => {
    const client = testQueryClient()
    render(
      <QueryClientProvider client={client}>
        <QuestionForm sessionId="s1" toolUseId="a" questions={[{ question: 'Première ?', options: [{ label: 'Un' }] }]} collapsible />
        <QuestionForm sessionId="s2" toolUseId="b" questions={[{ question: 'Seconde ?', options: [{ label: 'Deux' }] }]} collapsible />
      </QueryClientProvider>,
    )
    // Outside focus: neither dock collapses
    fireEvent.keyDown(window, { key: 'Escape' })
    expect(screen.getByRole('button', { name: 'Un' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Deux' })).toBeInTheDocument()
    // Inside first dock: only the first collapses
    const first = screen.getByRole('button', { name: 'Un' })
    first.focus()
    fireEvent.keyDown(first, { key: 'Escape' })
    expect(screen.queryByRole('button', { name: 'Un' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Deux' })).toBeInTheDocument()
  })

  it('opens as a mobile bottom sheet when sheet=true, collapses to bar and reopens with state intact', () => {
    renderForm(THREE, { collapsible: true, sheet: true })
    const dialog = screen.getByRole('dialog', { name: 'Question 1/3' })
    fireEvent.click(within(dialog).getByRole('button', { name: 'Question 3 : Cartes' }))
    fireEvent.click(within(dialog).getByRole('button', { name: 'Light' }))

    // Lower via grabber button
    fireEvent.click(within(dialog).getByRole('button', { name: 'Rabaisser la question' }))
    expect(screen.queryByRole('dialog')).toBeNull()
    const bar = screen.getByRole('button', { name: /Question en attente.*1\/3 répondue/ })

    // Reopen restores sheet and checked option
    fireEvent.click(bar)
    const reopened = screen.getByRole('dialog', { name: 'Question 3/3' })
    expect(within(reopened).getByRole('button', { name: 'Light' })).toHaveAttribute('aria-pressed', 'true')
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
