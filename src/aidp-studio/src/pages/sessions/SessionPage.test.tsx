import { fireEvent, screen, waitFor, within } from '@testing-library/react'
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

  it('opens the matching file input from the attach menu (refs read in the click handler only)', async () => {
    mockApi({
      'GET /sessions/s1': { body: { id: 's1', title: 'Saut mural', status: 'running', provider: 'claude' } },
      'GET /sessions/s1/git': { body: { branch: 'b', isWorktree: false, worktreeRoot: '', ci: null, pr: null } },
      'GET /sessions/s1/activity': { body: { total: 0, subagents: [], background: [] } },
      'GET /sessions/s1/changes': { body: { files: [] } },
    })
    const click = vi.spyOn(HTMLInputElement.prototype, 'click').mockImplementation(() => {})
    renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
    fireEvent.click(await screen.findByRole('button', { name: 'Ajouter' }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Image' }))
    expect(click).toHaveBeenCalledTimes(1)
    fireEvent.click(screen.getByRole('button', { name: 'Ajouter' }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Lien externe' }))
    expect(screen.getByLabelText('Adresse du lien')).toBeInTheDocument()
    expect(click).toHaveBeenCalledTimes(1)
    click.mockRestore()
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
    await userEvent.click(within(dialog).getByRole('button', { name: 'Fermer le panneau' }))
    const box = screen.getByLabelText('Message à claude')
    await userEvent.type(box, '@Play')
    expect(await screen.findByRole('option', { name: 'Assets/Scripts/Player.cs' })).toBeInTheDocument()
  })

  it('shows Rewind on user turn checkpoint and confirms rewind (S1)', async () => {
    let rewound = false
    mockApi({
      'GET /sessions/s1': { body: { id: 's1', title: 'Saut mural', status: 'done', provider: 'claude', prompt: 'Ajoute un double saut' } },
      'GET /sessions/s1/checkpoints': {
        body: {
          canRewind: true,
          providerSupportsConversationRewind: true,
          canFork: true,
          checkpoints: [{ turn: 1, sha: 'abc1234def5678', refName: 'refs/aidp/checkpoints/s1/1', createdAt: '2026-12-13T10:00:00Z', label: 'Ajoute un double saut' }],
        },
      },
      'POST /sessions/s1/rewind': () => {
        rewound = true
        return { body: { ok: true, turn: 1, sha: 'abc1234def5678', conversationRewound: false } }
      },
      'GET /sessions/s1/git': { body: { branch: 'feat/412', isWorktree: true, worktreeRoot: '/wt/412', ci: null, pr: null } },
      'GET /sessions/s1/activity': { body: { total: 0, subagents: [], background: [] } },
      'GET /sessions/s1/changes': { body: { files: [] } },
    })
    renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
    const rewindBtn = await screen.findByRole('button', { name: /Rembobiner/ })
    fireEvent.click(rewindBtn)
    const dialog = await screen.findByRole('dialog', { name: 'Rembobiner au tour 1' })
    fireEvent.click(within(dialog).getByRole('button', { name: 'Rembobiner le worktree' }))
    expect(await screen.findByText(/Worktree restauré au tour 1/)).toBeInTheDocument()
    expect(rewound).toBe(true)
  })

  it('disables fork with tooltip when provider does not support it (S2)', async () => {
    mockApi({
      'GET /sessions/s1': { body: { id: 's1', title: 'Saut mural', status: 'done', provider: 'hermes', prompt: 'Teste' } },
      'GET /sessions/s1/checkpoints': {
        body: {
          canRewind: false,
          blockedReason: 'Worktree principal non isolé',
          providerSupportsConversationRewind: false,
          canFork: false,
          forkBlockedReason: 'Bifurcation non disponible pour ce fournisseur.',
          checkpoints: [],
        },
      },
      'GET /sessions/s1/git': { body: { branch: 'main', isWorktree: false, worktreeRoot: '', ci: null, pr: null } },
      'GET /sessions/s1/activity': { body: { total: 0, subagents: [], background: [] } },
      'GET /sessions/s1/changes': { body: { files: [] } },
    })
    renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
    const forkBtn = await screen.findByRole('button', { name: 'Bifurquer' })
    expect(forkBtn).toBeDisabled()
    expect(forkBtn).toHaveAttribute('title', 'Bifurcation non disponible pour ce fournisseur.')
  })

  it('shows proposed plan and Validate & Build button in Plan mode (S3)', async () => {
    let modeBody: unknown = null
    mockApi({
      'GET /sessions/s1': {
        body: {
          id: 's1',
          title: 'Plan archi',
          status: 'done',
          provider: 'claude',
          permissionMode: 'plan',
          prompt: 'Propose un plan',
          lastText: '1. Ajouter PlayerJump.cs\n2. Tester en EditMode',
        },
      },
      'GET /sessions/s1/events': {
        body: [
          {
            kind: 'tool_use',
            toolUseId: 'tu1',
            name: 'ExitPlanMode',
            input: { plan: '1. Ajouter PlayerJump.cs\n2. Tester en EditMode' },
          },
        ],
      },
      'GET /sessions/launch-defaults?provider=claude': {
        body: { provider: 'claude', models: [], permissionModes: ['default', 'acceptEdits', 'plan'], permissionMode: 'default', permissionNote: null, tiers: [] },
      },
      'POST /sessions/s1/mode': (req) => {
        modeBody = req.body
        return { body: { sessionId: 's2', permissionMode: 'accept_edits', switched: true, note: 'Session reprise en mode Build.' } }
      },
      'GET /sessions/s1/git': { body: { branch: 'feat/412', isWorktree: true, worktreeRoot: '/wt/412', ci: null, pr: null } },
      'GET /sessions/s1/activity': { body: { total: 0, subagents: [], background: [] } },
      'GET /sessions/s1/changes': { body: { files: [] } },
    })
    renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
    expect(await screen.findByText(/Ajouter PlayerJump.cs/)).toBeInTheDocument()
    const approveBtn = await screen.findByRole('button', { name: 'Valider le plan et construire' })
    fireEvent.click(approveBtn)
    await waitFor(() => expect(modeBody).toMatchObject({ mode: 'build' }))
  })

  it('renames the session from the desktop and mobile headers', async () => {
    let patchBody: unknown = null
    mockApi({
      'GET /sessions/s1': { body: { id: 's1', title: 'Ancien', status: 'running', provider: 'claude' } },
      'PATCH /sessions/s1': (req) => {
        patchBody = req.body
        return { body: { id: 's1', title: 'Renommé', status: 'running', provider: 'claude' } }
      },
      'GET /sessions/s1/git': { body: { branch: 'main', isWorktree: false, worktreeRoot: '', ci: null, pr: null } },
      'GET /sessions/s1/activity': { body: { total: 0, subagents: [], background: [] } },
      'GET /sessions/s1/changes': { body: { files: [] } },
    })
    renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
    fireEvent.click(await screen.findByRole('button', { name: 'Renommer Ancien' }))
    const input = screen.getByLabelText('Renommer la session')
    fireEvent.change(input, { target: { value: '  Renommé  ' } })
    fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(patchBody).toEqual({ title: 'Renommé' }))
  })

  it('renames the session from the mobile header', async () => {
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('max-width: 767'), media: query, addEventListener: () => {}, removeEventListener: () => {} }))
    try {
      let patchBody: unknown = null
      mockApi({
        'GET /sessions/s1': { body: { id: 's1', title: 'Mobile old', status: 'running', provider: 'claude' } },
        'PATCH /sessions/s1': (req) => {
          patchBody = req.body
          return { body: { id: 's1', title: 'Mobile new', status: 'running', provider: 'claude' } }
        },
        'GET /sessions/s1/git': { body: { branch: 'main', isWorktree: false, worktreeRoot: '', ci: null, pr: null } },
        'GET /sessions/s1/activity': { body: { total: 0, subagents: [], background: [] } },
        'GET /sessions/s1/changes': { body: { files: [] } },
      })
      renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
      fireEvent.click(await screen.findByRole('button', { name: 'Renommer Mobile old' }))
      const input = screen.getByLabelText('Renommer la session')
      fireEvent.change(input, { target: { value: '  Mobile new  ' } })
      fireEvent.keyDown(input, { key: 'Enter' })
      await waitFor(() => expect(patchBody).toEqual({ title: 'Mobile new' }))
    } finally {
      vi.unstubAllGlobals()
    }
  })

  it('defers git, checkpoints and changes queries on mobile until the side panel opens', async () => {
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('max-width: 767'), media: query, addEventListener: () => {}, removeEventListener: () => {} }))
    try {
      const calls = mockApi({
        'GET /sessions/s1': { body: { id: 's1', title: 'Mobile session', status: 'running', provider: 'claude' } },
        'GET /sessions/s1/git': { body: { branch: 'feat/mobile', isWorktree: false, worktreeRoot: '', ci: null, pr: null } },
        'GET /sessions/s1/checkpoints': { body: { canRewind: false, providerSupportsConversationRewind: false, canFork: false, checkpoints: [] } },
        'GET /sessions/s1/activity': { body: { total: 0, subagents: [], background: [] } },
        'GET /sessions/s1/changes?pr=0': { body: { files: [] } },
      })
      renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
      expect(await screen.findByText('Mobile session')).toBeInTheDocument()
      const detailPaths = () => calls.filter((c) => /\/(git|checkpoints|changes)(\?|$)/.test(c.path))
      expect(detailPaths()).toHaveLength(0)
      fireEvent.click(screen.getByRole('button', { name: 'Plus d’actions' }))
      fireEvent.click(await screen.findByRole('menuitem', { name: 'Panneau de session' }))
      await waitFor(() => expect(detailPaths().map((c) => c.path).sort()).toEqual([
        '/sessions/s1/changes?pr=0',
        '/sessions/s1/checkpoints',
        '/sessions/s1/git',
      ]))
    } finally {
      vi.unstubAllGlobals()
    }
  })
})
