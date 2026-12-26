import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { Ticket } from '../../api/types'
import { mockApi, renderPage } from '../../test/harness'
import BoardPage from './BoardPage'
import { VIRTUALIZE_ABOVE } from './Column'

const ready: Ticket = {
  key: 'GH-12',
  summary: 'Dash en l’air',
  status: 'todo',
  labels: ['aidp:ready'],
  route: 'code',
  milestone: { title: 'Vertical slice', dueOn: null },
  githubNumber: 12,
}
const running: Ticket = {
  key: 'GH-13',
  summary: 'Sprite du héros',
  status: 'in-progress',
  labels: ['aidp:in-progress'],
  route: 'art',
  githubNumber: 13,
  flowSummary: {
    flowKey: 'GH-13',
    status: 'running',
    phase: 'implement',
    stepId: 'art-produce',
    iteration: 1,
    startedAt: new Date(Date.now() - 12 * 60_000).toISOString(),
  },
}

describe('BoardPage', () => {
  const bug: Ticket = { key: 'GH-20', summary: 'Crash au dash', status: 'todo', labels: ['bug'], tags: ['aidp/bug'], type: 'Bug', githubNumber: 20 }
  const done: Ticket = { key: 'GH-30', summary: 'Déjà fait', status: 'done', githubNumber: 30 }

  it('shows bugs in the same column as the other tickets, marked, on one single board', async () => {
    mockApi({ 'GET /tickets': { body: [ready, bug] }, 'GET /queue': { body: [] } })
    renderPage(BoardPage)
    const column = await screen.findByRole('region', { name: 'Prêtes' })
    expect(within(column).getByText('#20')).toBeInTheDocument()
    expect(within(column).getByText('#12')).toBeInTheDocument()
    expect(screen.getByTestId('card-GH-20')).toHaveAttribute('data-bug', 'true')
    expect(screen.getByTestId('card-GH-12')).not.toHaveAttribute('data-bug')
    expect(screen.queryByRole('region', { name: 'Board bugs' })).not.toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Faites' })).not.toBeInTheDocument()
  })

  it('works with or without done tickets in the payload', async () => {
    mockApi({ 'GET /tickets': { body: [ready, done] }, 'GET /queue': { body: [] } })
    renderPage(BoardPage)
    await screen.findByText('Dash en l’air')
    expect(screen.queryByText('Déjà fait')).not.toBeInTheDocument()
  })

  it('filters Tous / Dev / Bugs with counts and remembers the choice', async () => {
    localStorage.removeItem('aidp.board.kind')
    mockApi({ 'GET /tickets': { body: [ready, bug] }, 'GET /queue': { body: [] } })
    renderPage(BoardPage)
    await screen.findByText('Crash au dash')
    const group = screen.getByRole('group', { name: 'Type de ticket' })
    expect(within(group).getByRole('button', { name: 'Tous 2' })).toHaveAttribute('aria-pressed', 'true')
    fireEvent.click(within(group).getByRole('button', { name: 'Bugs 1' }))
    expect(screen.queryByText('Dash en l’air')).not.toBeInTheDocument()
    expect(screen.getByText('Crash au dash')).toBeInTheDocument()
    expect(localStorage.getItem('aidp.board.kind')).toBe('bug')
    fireEvent.click(within(group).getByRole('button', { name: 'Dev 1' }))
    expect(screen.queryByText('Crash au dash')).not.toBeInTheDocument()
    expect(screen.getByText('Dash en l’air')).toBeInTheDocument()
    localStorage.removeItem('aidp.board.kind')
  })

  it('shows the cards in their column with number, route, milestone, step and cost', async () => {
    mockApi({
      'GET /tickets': { body: [ready, running] },
      'GET /queue': { body: [] },
      'GET /tickets/costs?keys=GH-12,GH-13': {
        body: { 'GH-12': { costUsd: 1.5, totals: { totalTokens: 0 } }, 'GH-13': { costUsd: 0.25, totals: { totalTokens: 0 } } },
      },
    })
    renderPage(BoardPage)
    const readyColumn = await screen.findByRole('region', { name: 'Prêtes' })
    expect(within(readyColumn).getByText('#12')).toBeInTheDocument()
    expect(await within(readyColumn).findByText(/1,50/)).toBeInTheDocument()
    const doing = screen.getByRole('region', { name: 'Réalisation' })
    expect(within(doing).getByText('art-produce')).toBeInTheDocument()
    expect(within(doing).getByLabelText('Route Art')).toBeInTheDocument()
    expect(await within(doing).findByText(/0,25/)).toBeInTheDocument()
    expect(within(doing).getByText('12 min')).toBeInTheDocument()
  })

  it('asks the costs once for the board tickets, never per card', async () => {
    const calls = mockApi({
      'GET /tickets': { body: [ready, running] },
      'GET /queue': { body: [] },
      'GET /tickets/costs?keys=GH-12,GH-13': { body: { 'GH-12': { costUsd: 1.5, totals: { totalTokens: 2000 } } } },
    })
    renderPage(BoardPage)
    expect(await screen.findByText(/1,50/)).toBeInTheDocument()
    expect(calls.filter((c) => c.path === '/tickets/costs?keys=GH-12,GH-13')).toHaveLength(1)
    expect(calls.filter((c) => c.path.endsWith('/cost'))).toHaveLength(0)
  })

  it('works, with no per-card request, when the costs route answers 404', async () => {
    const calls = mockApi({ 'GET /tickets': { body: [ready, running] }, 'GET /queue': { body: [] } })
    renderPage(BoardPage)
    await screen.findByText('Dash en l’air')
    await waitFor(() => expect(calls.filter((c) => c.path === '/tickets/costs?keys=GH-12,GH-13')).toHaveLength(1))
    expect(calls.filter((c) => c.path.endsWith('/cost'))).toHaveLength(0)
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(screen.getByText('Sprite du héros')).toBeInTheDocument()
  })

  it('filters by route', async () => {
    mockApi({ 'GET /tickets': { body: [ready, running] }, 'GET /queue': { body: [] } })
    renderPage(BoardPage)
    await screen.findByText('Dash en l’air')
    fireEvent.change(screen.getByLabelText('Filtrer par route'), { target: { value: 'art' } })
    expect(screen.queryByText('Dash en l’air')).not.toBeInTheDocument()
    expect(screen.getByText('Sprite du héros')).toBeInTheDocument()
  })

  it('launches a ready ticket and asks confirmation before cancelling', async () => {
    const calls = mockApi({
      'GET /tickets': { body: [ready] },
      'GET /queue': { body: [] },
      'POST /tickets/GH-12/start': { body: { ok: true } },
      'POST /tickets/GH-12/cancel': { body: { ok: true } },
    })
    renderPage(BoardPage)
    fireEvent.click(await screen.findByLabelText('Actions #12'))
    fireEvent.click(screen.getByRole('button', { name: 'Lancer maintenant' }))
    await waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.path === '/tickets/GH-12/start')).toBe(true))

    fireEvent.click(screen.getByRole('button', { name: 'Annuler' }))
    expect(calls.some((c) => c.path === '/tickets/GH-12/cancel')).toBe(false)
    fireEvent.click(screen.getByRole('button', { name: 'Non' }))
    expect(calls.some((c) => c.path === '/tickets/GH-12/cancel')).toBe(false)

    fireEvent.click(screen.getByRole('button', { name: 'Annuler' }))
    fireEvent.click(screen.getByRole('button', { name: 'Oui, confirmer' }))
    await waitFor(() => expect(calls.some((c) => c.path === '/tickets/GH-12/cancel')).toBe(true))
  })

  it('shows a quiet "bientôt disponible" when Sync GitHub is not in the daemon', async () => {
    mockApi({ 'GET /tickets': { body: [] }, 'GET /queue': { body: [] } })
    renderPage(BoardPage)
    fireEvent.click(await screen.findByRole('button', { name: 'Sync GitHub' }))
    expect(await screen.findByTestId('soon')).toHaveTextContent('bientôt disponible')
    expect(screen.queryByRole('status')).not.toBeInTheDocument()
  })

  it('virtualizes a column past the threshold', async () => {
    const many = Array.from({ length: VIRTUALIZE_ABOVE + 30 }, (_, index): Ticket => ({
      key: `GH-${1000 + index}`,
      summary: `Carte ${index}`,
      status: 'todo',
      githubNumber: 1000 + index,
    }))
    vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(400)
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(280)
    mockApi({ 'GET /tickets': { body: many }, 'GET /queue': { body: [] } })
    renderPage(BoardPage)
    const list = await screen.findByTestId('virtual-list')
    const rendered = await within(list).findAllByRole('article')
    expect(rendered.length).toBeGreaterThan(0)
    expect(rendered.length).toBeLessThan(many.length)
  })

  it('opens the right panel when selecting a ticket with session and diff links', async () => {
    mockApi({ 'GET /tickets': { body: [ready] }, 'GET /queue': { body: [] } })
    renderPage(BoardPage)
    fireEvent.click(await screen.findByRole('button', { name: /#12.*Dash en l’air/ }))
    const panel = screen.getByRole('complementary', { name: 'Détails #12' })
    expect(within(panel).getByRole('link', { name: 'Ouvrir la session' })).toBeInTheDocument()
    expect(within(panel).getByRole('link', { name: 'Voir le diff' })).toHaveAttribute('href', '/diff?key=GH-12')
    fireEvent.click(within(panel).getByRole('button', { name: 'Fermer le panneau' }))
    expect(screen.queryByRole('complementary', { name: 'Détails #12' })).not.toBeInTheDocument()
  })

  it('switches to the list and the roadmap, remembers the view, saves and deletes a named view', async () => {
    mockApi({ 'GET /tickets': { body: [ready, running, done] }, 'GET /queue': { body: [] } })
    renderPage(BoardPage)
    await screen.findByText('Dash en l’air')
    const switcher = screen.getByRole('group', { name: 'Vue du board' })
    fireEvent.click(within(switcher).getByRole('button', { name: 'Liste' }))
    expect(screen.getByRole('table')).toBeInTheDocument()
    fireEvent.click(screen.getByTestId('row-GH-12'))
    expect(screen.getByRole('complementary', { name: 'Détails #12' })).toBeInTheDocument()
    fireEvent.click(within(switcher).getByRole('button', { name: 'Roadmap' }))
    const group = screen.getByRole('region', { name: 'Jalon Vertical slice' })
    expect(within(group).getByRole('progressbar')).toHaveAttribute('aria-valuenow', '0')
    expect(screen.getByRole('region', { name: 'Jalon Sans jalon' })).toBeInTheDocument()
    expect(localStorage.getItem('aidp.board.view')).toBe('"roadmap"')
    fireEvent.click(screen.getByRole('button', { name: 'Enregistrer la vue' }))
    fireEvent.change(screen.getByLabelText('Nom de la vue'), { target: { value: 'Jalons' } })
    fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    fireEvent.click(within(switcher).getByRole('button', { name: 'Kanban' }))
    fireEvent.change(screen.getByLabelText('Appliquer une vue sauvegardée'), { target: { value: 'Jalons' } })
    expect(within(switcher).getByRole('button', { name: 'Roadmap' })).toHaveAttribute('aria-pressed', 'true')
    fireEvent.click(screen.getByRole('button', { name: /Supprimer « Jalons »/ }))
    expect(screen.queryByLabelText('Appliquer une vue sauvegardée')).not.toBeInTheDocument()
  })
})
