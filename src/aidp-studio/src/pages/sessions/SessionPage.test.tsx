import { fireEvent, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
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

  it('opens the side panel as a drawer below 1280px when toggled from the header (B4)', async () => {
    mockApi({
      'GET /sessions/s1': { body: { id: 's1', title: 'Saut mural', status: 'running', provider: 'claude' } },
      'GET /sessions/s1/git': { body: { branch: 'feat/412', isWorktree: true, worktreeRoot: '/wt/412', ci: null, pr: null } },
      'GET /sessions/s1/activity': { body: { total: 0, subagents: [], background: [] } },
      'GET /sessions/s1/changes': { body: { files: [{ path: 'WallJump.cs', insertions: 10, deletions: 2 }] } },
    })
    renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
    const toggle = await screen.findByRole('button', { name: 'Panneau de session' })
    expect(screen.queryByRole('dialog', { name: 'Panneau de session' })).not.toBeInTheDocument()
    fireEvent.click(toggle)
    const dialog = await screen.findByRole('dialog', { name: 'Panneau de session' })
    expect(within(dialog).getByText(/Worktree/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Fermer le panneau' }))
    expect(screen.queryByRole('dialog', { name: 'Panneau de session' })).not.toBeInTheDocument()
  })

  it('pins agent todos in the side panel, shows /compact only when supported, and autocompletes @files', async () => {
    mockApi({
      'GET /sessions/s1': {
        body: {
          id: 's1',
          title: 'Saut mural',
          status: 'running',
          provider: 'claude',
          context: { tokens: 50000, window: 200000, percent: 25 },
          tasks: [{ id: '1', subject: 'Corriger saut', status: 'in_progress' }],
        },
      },
      'GET /sessions/s1/commands': { body: { items: [{ name: 'compact', kind: 'command', description: 'Compacter' }] } },
      'GET /sessions/s1/files/list?limit=15': { body: { files: ['Assets/Scripts/Player.cs'], truncated: false } },
      'GET /sessions/s1/files/list?limit=15&q=Play': { body: { files: ['Assets/Scripts/Player.cs'], truncated: false } },
      'GET /sessions/s1/git': { body: { branch: 'feat/412', isWorktree: false, worktreeRoot: '', ci: null, pr: null } },
      'GET /sessions/s1/activity': { body: { total: 0, subagents: [], background: [] } },
      'GET /sessions/s1/changes': { body: { files: [] } },
    })
    renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
    expect((await screen.findAllByText('50 k / 200 k (25 %)')).length).toBeGreaterThan(0)
    expect(await screen.findByRole('button', { name: '/compact' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Panneau de session' }))
    const dialog = await screen.findByRole('dialog', { name: 'Panneau de session' })
    expect(within(dialog).getByText(/Corriger saut/)).toBeInTheDocument()
    const box = screen.getByLabelText('Message à claude')
    await userEvent.type(box, '@Play')
    expect(await screen.findByRole('option', { name: 'Assets/Scripts/Player.cs' })).toBeInTheDocument()
  })
})
