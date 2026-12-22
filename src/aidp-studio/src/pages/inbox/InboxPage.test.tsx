import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { InboxEntry, Ticket } from '../../api/types'
import { InboxBadge } from '../../components/InboxBadge'
import { mockApi, renderPage } from '../../test/harness'
import { groupInbox, inboxTotal, parseFlowDecision } from './groups'
import InboxPage from './InboxPage'

const entry = (over: Partial<InboxEntry>): InboxEntry => ({
  kind: 'flow.human',
  action: 'decide',
  title: 'x',
  at: '2026-11-06T10:00:00Z',
  urgency: 5,
  ...over,
})
const merge = entry({ title: 'Merger la PR de GH-12', detail: 'GH-12 / merge_gate', fingerprint: 'f1' })
const overrun = entry({ title: 'Budget dépassé', detail: 'GH-13 / budget_gate', fingerprint: 'f2' })
const question = entry({ kind: 'gate', action: 'reply', title: 'Quel style ?', sessionId: 's1' })
const running = entry({ kind: 'runningSession', action: 'open', title: 'Session en cours' })
const blocked: Ticket = { key: 'GH-14', summary: 'Salle du boss', status: 'blocked: ci-failed', githubNumber: 14 }
const ready: Ticket = { key: 'GH-15', summary: 'Prête', status: 'todo' }

describe('groupInbox', () => {
  it('splits merges, budget, questions and blocked issues, and skips plain running sessions', () => {
    const groups = groupInbox([merge, overrun, question, running], [blocked, ready])
    expect(groups.merges.map((item) => item.key)).toEqual(['GH-12'])
    expect(groups.merges[0]?.stepId).toBe('merge_gate')
    expect(groups.budget.map((item) => item.key)).toEqual(['GH-13'])
    expect(groups.questions).toHaveLength(1)
    expect(groups.blocked.map((ticket) => ticket.key)).toEqual(['GH-14'])
    expect(inboxTotal(groups)).toBe(4)
  })

  it('refuses a flow.human entry whose detail is not "<key> / <step>"', () => {
    expect(parseFlowDecision(entry({ detail: 'n’importe quoi' }))).toBeNull()
  })
})

describe('InboxPage', () => {
  it('merges in one click through the approve route of the gate', async () => {
    const calls = mockApi({
      'GET /inbox': { body: [merge, question] },
      'GET /tickets': { body: [blocked] },
      'GET /sessions/s1': { body: { id: 's1', status: 'running', pendingQuestion: { toolUseId: 't', questions: [{ question: 'Quel style ?', options: [{ label: 'Pixel' }] }] } } },
      'POST /flows/GH-12/steps/merge_gate/approve': { body: { ok: true } },
    })
    renderPage(InboxPage)
    expect(await screen.findByLabelText('Réponse : Quel style ?')).toBeInTheDocument()
    const queue = screen.getByRole('list', { name: "File d'approbations" })
    expect(within(queue).getByText(/ci-failed/)).toBeInTheDocument()
    fireEvent.click(within(queue).getByRole('button', { name: /Merger la PR de GH-12/ }))
    const detail = screen.getByRole('region', { name: "Détail de l'élément" })
    fireEvent.click(await within(detail).findByRole('button', { name: /Merger/ }))
    await waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.path === '/flows/GH-12/steps/merge_gate/approve')).toBe(true))
  })

  it('shows the gate context of a decision', async () => {
    mockApi({
      'GET /inbox': { body: [merge] },
      'GET /tickets': { body: [] },
      'GET /flows/GH-12': { body: { key: 'GH-12', status: 'waiting_human', steps: {}, def: { id: 'f', version: 1, steps: [] }, inbox: [{ id: 'i', step: 'merge_gate', iteration: 1, created_at: 'x', prompt: 'Merger', context: { from_step: 'spec', spec_issues: ['Cas limite manquant'] } }] } },
    })
    renderPage(InboxPage)
    expect(await screen.findByText('Cas limite manquant')).toBeInTheDocument()
    expect(screen.getByText('À corriger')).toBeInTheDocument()
  })

  it('answers a session question with the answers body', async () => {
    const calls = mockApi({
      'GET /inbox': { body: [question] },
      'GET /tickets': { body: [] },
      'GET /sessions/s1': { body: { id: 's1', status: 'running', pendingQuestion: { toolUseId: 't', questions: [{ question: 'Quel style ?' }] } } },
      'POST /sessions/s1/reply': { body: { ok: true } },
    })
    renderPage(InboxPage)
    fireEvent.change(await screen.findByLabelText('Réponse : Quel style ?'), { target: { value: 'Pixel' } })
    fireEvent.click(screen.getByRole('button', { name: 'Répondre' }))
    await waitFor(() =>
      expect(calls.find((c) => c.path === '/sessions/s1/reply')?.body).toEqual({ answers: { 'Quel style ?': { answer: 'Pixel' } }, toolUseId: 't' }),
    )
  })

  it('shows the empty state', async () => {
    mockApi({ 'GET /inbox': { body: [] }, 'GET /tickets': { body: [] } })
    renderPage(InboxPage)
    expect(await screen.findByText(/Rien n.attend/)).toBeInTheDocument()
  })
})

describe('InboxBadge', () => {
  it('counts the entries and the blocked issues, like the page', async () => {
    mockApi({ 'GET /inbox': { body: [merge, question, running] }, 'GET /tickets': { body: [blocked, ready] } })
    renderPage(InboxBadge)
    expect(await screen.findByLabelText('3 en attente')).toBeInTheDocument()
  })
})


describe('InboxPage session questions', () => {
  const answerCalls = (calls: ReturnType<typeof mockApi>) => calls.filter((c) => c.method === 'POST' && c.path === '/sessions/s1/reply')
  const withQuestion = (q: object) =>
    mockApi({
      'GET /inbox': { body: [question] },
      'GET /tickets': { body: [] },
      'GET /sessions/s1': { body: { id: 's1', status: 'running', pendingQuestion: { toolUseId: 't', questions: [q] } } },
      'POST /sessions/s1/reply': { body: { ok: true } },
    })

  it('answers a multi-select question with the picked options', async () => {
    const calls = withQuestion({ question: 'Quels ?', multiSelect: true, options: [{ label: 'A' }, { label: 'B' }, { label: 'C' }] })
    renderPage(InboxPage)
    fireEvent.click(await screen.findByRole('button', { name: 'A' }))
    fireEvent.click(screen.getByRole('button', { name: 'C' }))
    fireEvent.click(screen.getByRole('button', { name: 'Répondre' }))
    await waitFor(() => expect(answerCalls(calls)).toHaveLength(1))
    expect(answerCalls(calls)[0]?.body).toEqual({ answers: { 'Quels ?': { answer: 'A, C' } }, toolUseId: 't' })
  })

  it('allows a tool permission in one tap', async () => {
    const calls = withQuestion({ question: 'Allow this Claude action?', options: [{ label: 'Allow', description: 'Bash ls' }, { label: 'Deny' }] })
    renderPage(InboxPage)
    fireEvent.click(await screen.findByRole('button', { name: /Autoriser/ }))
    await screen.findByText('Réponse envoyée')
    expect(screen.getByRole('button', { name: /Autoriser/ })).toBeDisabled()
    expect(screen.getByRole('button', { name: /Refuser/ })).toBeDisabled()
    await waitFor(() => expect(answerCalls(calls)).toHaveLength(1))
    expect(answerCalls(calls)[0]?.body).toEqual({ answers: { 'Allow this Claude action?': { answer: 'Allow' } }, toolUseId: 't' })
  })

  it('navigates with j/k and approves with a, but ignores shortcuts while typing (A3)', async () => {
    const calls = mockApi({
      'GET /inbox': { body: [question, merge] },
      'GET /tickets': { body: [] },
      'GET /sessions/s1': { body: { id: 's1', status: 'running', pendingQuestion: { toolUseId: 't', questions: [{ question: 'Quel style ?' }] } } },
      'POST /flows/GH-12/steps/merge_gate/approve': { body: { ok: true } },
    })
    renderPage(InboxPage)
    const input = await screen.findByLabelText('Réponse : Quel style ?')
    // Typing in input must not trigger j/k navigation
    fireEvent.keyDown(input, { key: 'j' })
    expect(screen.getByText('1 sur 2')).toBeInTheDocument()
    // Outside input, j moves to merge item and a approves it
    fireEvent.keyDown(window, { key: 'j' })
    expect(await screen.findByText('2 sur 2')).toBeInTheDocument()
    fireEvent.keyDown(window, { key: 'a' })
    await waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.path === '/flows/GH-12/steps/merge_gate/approve')).toBe(true))
  })

  it('requires confirmation on r shortcut just like ActionButton', async () => {
    const calls = mockApi({
      'GET /inbox': { body: [overrun] },
      'GET /tickets': { body: [] },
      'POST /flows/GH-13/steps/budget_gate/reject': { body: { ok: true } },
    })
    renderPage(InboxPage)
    await screen.findByRole('button', { name: /Refuser/ })
    fireEvent.keyDown(window, { key: 'r' })
    const confirmBtn = await screen.findByRole('button', { name: 'Oui, confirmer' })
    expect(calls.some((c) => c.path === '/flows/GH-13/steps/budget_gate/reject')).toBe(false)
    fireEvent.click(confirmBtn)
    await waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.path === '/flows/GH-13/steps/budget_gate/reject')).toBe(true))
  })
})

describe('InboxPage modelUpdate', () => {
  const modelEntry = entry({ kind: 'modelUpdate', action: 'decide', title: 'Nouveau modèle disponible', detail: 'gemini-4-hydrogen', fingerprint: 'prop-1' })
  const proposal = {
    id: 'prop-1',
    createdAt: '2026-12-21T10:00:00Z',
    updatedAt: '2026-12-21T10:00:00Z',
    status: 'pending',
    message: null,
    changes: [
      {
        old: 'claude-sonnet-5-6',
        new: 'claude-sonnet-5-7',
        provider: 'anthropic',
        oldPrice: { input: 2, output: 10 },
        newPrice: { input: 2.5, output: 12 },
        releaseDate: '2026-12-25',
      },
    ],
    codenames: [
      {
        id: 'gemini-4-hydrogen',
        series: 'hydrogen',
        provider: 'antigravity',
        price: { input: 1.5, output: 7.5 },
        releaseDate: '2026-12-21',
        replaceable: ['gemini-4-neon-medium', 'gemini-4-neon-high'],
      },
    ],
  }

  it('renders changes, prices, codename selector and posts apply with map', async () => {
    const calls = mockApi({
      'GET /inbox': { body: [modelEntry] },
      'GET /tickets': { body: [] },
      'GET /inbox/model-update': { body: proposal },
      'POST /inbox/model-update/decide': { body: { ...proposal, status: 'applying' } },
    })
    renderPage(InboxPage)
    expect(await screen.findByText('claude-sonnet-5-7')).toBeInTheDocument()
    expect(screen.getByText(/in 2 \/ out 10/)).toBeInTheDocument()
    fireEvent.change(screen.getByLabelText('Remplace pour gemini-4-hydrogen'), { target: { value: 'gemini-4-neon-medium' } })
    fireEvent.click(screen.getByRole('button', { name: 'Appliquer' }))
    await waitFor(() =>
      expect(calls.find((c) => c.path === '/inbox/model-update/decide')?.body).toEqual({
        decision: 'apply',
        map: { 'gemini-4-neon-medium': 'gemini-4-hydrogen' },
      }),
    )
  })

  it('posts ignore and displays failed status message', async () => {
    const calls = mockApi({
      'GET /inbox': { body: [modelEntry] },
      'GET /tickets': { body: [] },
      'GET /inbox/model-update': { body: { ...proposal, status: 'failed', message: 'test échoué' } },
      'POST /inbox/model-update/decide': { body: { ...proposal, status: 'applying' } },
    })
    renderPage(InboxPage)
    expect(await screen.findByText('test échoué')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Ignorer' }))
    await waitFor(() =>
      expect(calls.find((c) => c.path === '/inbox/model-update/decide')?.body).toEqual({ decision: 'ignore' }),
    )
  })
})
