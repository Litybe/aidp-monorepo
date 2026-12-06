import { screen } from '@testing-library/react'
import { mockApi, renderPage } from '../../test/harness'
import SessionPage from './SessionPage'

describe('SessionPage', () => {
  it('opens a daemon terminal (a PC session) full page from a `term:` id', async () => {
    const terminal = { id: 't1', title: 'Session PC', cwd: 'C:/p', kind: 'claude', provider: 'claude', alive: true, cols: 100, rows: 30, startedAt: '' }
    mockApi({ 'GET /terminals': { body: { items: [terminal] } } })
    renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/term%3At1' })
    expect(await screen.findByText('Session PC')).toBeInTheDocument()
    expect(screen.getByLabelText('Commande terminal')).toBeInTheDocument()
  })
})
