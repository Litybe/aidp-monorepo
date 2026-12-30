import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { getUiPrefs, resetUiPrefs } from '../api/uiPrefs'
import type { SessionInfo } from '../api/types'
import { mockApi, renderPage } from '../test/harness'
import { Sidebar } from './Sidebar'

const chat = (over: Partial<SessionInfo>): SessionInfo => ({ id: 's1', status: 'running', title: 'Alpha', startedAt: '2026-11-06T10:00:00Z', ...over })
const projects = [
  { id: 'p1', name: 'Pixelhood', path: 'C:/p', runsCount: 0 },
  { id: 'p2', name: 'Aidp', path: 'C:/a', runsCount: 0 },
]

function setup() {
  mockApi({
    'GET /projects': { body: projects },
    'GET /remote-sessions': { body: [] },
    'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': { body: [{ session: chat({ id: 's1', title: 'Alpha', projectId: 'p1' }) }, { session: chat({ id: 's2', title: 'Beta', projectId: 'p2' }) }] },
    'GET /sessions/unified?origin=external': { body: [] },
    'GET /terminals': { body: { items: [] } },
  })
  renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
}

beforeEach(() => {
  localStorage.clear()
  resetUiPrefs()
  localStorage.setItem('aidp-studio.uiPrefs', JSON.stringify({ sessionGroupMode: 'status' }))
  resetUiPrefs()
})

describe('Sidebar', () => {
  it('shows Accueil, Board, Nouvelle conversation, then hides the other pages behind « Plus d\'options »', async () => {
    setup()
    const nav = await screen.findByRole('navigation', { name: 'Navigation' })
    expect(within(nav).getByRole('link', { name: 'Accueil' })).toBeInTheDocument()
    expect(within(nav).getByRole('link', { name: 'Board' })).toBeInTheDocument()
    expect(within(nav).getByRole('link', { name: 'Nouvelle conversation' })).toBeInTheDocument()
    expect(within(nav).queryByRole('link', { name: 'Inbox' })).toBeNull()
    const more = within(nav).getByRole('button', { name: "Plus d'options" })
    fireEvent.click(more)
    for (const label of ['Inbox', 'Agents', 'Unity', 'Art', 'Mémoire', 'Budget', 'Atelier', 'Sessions', 'Recherche', 'Réglages']) {
      expect(within(nav).getAllByRole('link', { name: new RegExp(label) }).length).toBeGreaterThan(0)
    }
    fireEvent.click(more)
    expect(within(nav).queryByRole('link', { name: 'Inbox' })).toBeNull()
  })

  it('groups by project, reorders projects and keeps the choice', async () => {
    setup()
    await screen.findByText('Alpha')
    fireEvent.click(screen.getByRole('button', { name: 'Projet' }))
    expect(getUiPrefs().sessionGroupMode).toBe('project')
    fireEvent.click(await screen.findByRole('button', { name: 'Descendre le projet Pixelhood' }))
    expect(getUiPrefs().projectOrder).toEqual(['p2', 'p1'])
    const titles = screen.getAllByText(/^(Alpha|Beta)$/).map((node) => node.textContent)
    expect(titles).toEqual(['Beta', 'Alpha'])
  })

  it('archives and deletes a session from its right-click menu, and hides archived ones', async () => {
    const calls = mockApi({
      'GET /projects': { body: projects },
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': { body: [{ session: chat({ id: 's1', title: 'Alpha' }) }, { session: chat({ id: 's2', title: 'Beta' }) }, { session: chat({ id: 's3', title: 'Gamma', archived: true }) }] },
      'GET /sessions/unified?origin=external': { body: [] },
      'GET /terminals': { body: { items: [] } },
      'PATCH /sessions/s1': { body: {} },
      'DELETE /sessions/s2': { body: { ok: true } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    await screen.findByText('Alpha')
    expect(screen.queryByText('Gamma')).toBeNull()
    fireEvent.contextMenu(screen.getByText('Alpha'))
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Archiver' }))
    await waitFor(() => expect(calls.find((call) => call.method === 'PATCH' && call.path === '/sessions/s1')?.body).toEqual({ archived: true }))
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    fireEvent.contextMenu(screen.getByText('Beta'))
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Supprimer' }))
    await waitFor(() => expect(calls.some((call) => call.method === 'DELETE' && call.path === '/sessions/s2')).toBe(true))
  })

  it('sets the colour and the icon of a session', async () => {
    setup()
    await screen.findByText('Alpha')
    fireEvent.click(screen.getByRole('button', { name: 'Actions de Alpha' }))
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Apparence' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Couleur rose' }))
    fireEvent.click(screen.getByRole('button', { name: 'Icône bolt' }))
    expect(getUiPrefs().sessionAppearance['s1']).toEqual({ color: 'rose', icon: 'bolt' })
  })

  it('opens the session menu, then the appearance popover, which stays open', async () => {
    setup()
    await screen.findByText('Alpha')
    fireEvent.click(screen.getByRole('button', { name: 'Actions de Alpha' }))
    expect(await screen.findByRole('menu', { name: 'Actions de la session' })).toBeInTheDocument()
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Apparence' }))
    await waitFor(() => expect(screen.queryByRole('menu')).toBeNull())
    expect(await screen.findByRole('dialog', { name: 'Apparence de la session' })).toBeInTheDocument()
  })

  it('sets the colour and the icon of a project from its header, in project mode', async () => {
    localStorage.setItem('aidp-studio.uiPrefs', JSON.stringify({ sessionGroupMode: 'project' }))
    resetUiPrefs()
    setup()
    await screen.findByText('Alpha')
    fireEvent.click(screen.getByRole('button', { name: 'Apparence du projet Pixelhood' }))
    expect(await screen.findByRole('dialog', { name: 'Apparence du projet' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Couleur blue' }))
    fireEvent.click(screen.getByRole('button', { name: 'Icône code' }))
    expect(getUiPrefs().projectAppearance['p1']).toEqual({ color: 'blue', icon: 'code' })
    expect(getUiPrefs().sessionAppearance['p1']).toBeUndefined()
    expect(screen.getByRole('button', { name: 'Pixelhood, 1' }).parentElement).toHaveStyle({ color: '#5b9bd5' })
  })

  it('shows active sub-agents as a badge on the row and in the hover card', async () => {
    mockApi({
      'GET /projects': { body: projects },
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': { body: [{ session: chat({ id: 's1', title: 'Alpha', activeSubagents: 2 }) }, { session: chat({ id: 's2', title: 'Beta' }) }] },
      'GET /sessions/s1/activity': { body: { total: 2, background: [], subagents: [{ id: 'a1', kind: 'delegate', label: 'Cartographie daemon', startedAt: 1, parentId: null, model: 'claude-haiku-5-5', effort: 'low', transcriptPath: null }] } },
      'GET /sessions/unified?origin=external': { body: [] },
      'GET /terminals': { body: { items: [] } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    const row = (await screen.findByText('Alpha')).closest('div.group\\/row') as HTMLElement
    expect(screen.getAllByTestId('subagent-badge')).toHaveLength(1)
    expect(within(row).getByTestId('subagent-badge')).toHaveTextContent('2')
    vi.useFakeTimers()
    try {
      fireEvent.mouseEnter(row)
      act(() => {
        vi.advanceTimersByTime(260)
      })
      expect(within(screen.getByTestId('session-hover')).getByText('2 actifs')).toBeInTheDocument()
      vi.useRealTimers()
      expect(await within(screen.getByTestId('session-hover')).findByText('Cartographie daemon')).toBeInTheDocument()
      expect(within(screen.getByTestId('session-hover')).getByText('claude-haiku-5-5 · low')).toBeInTheDocument()
    } finally {
      vi.useRealTimers()
    }
  })

  it('tags a waiting_user row « À répondre » and an idle row « Inactif »', async () => {
    mockApi({
      'GET /projects': { body: projects },
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': { body: [{ session: chat({ id: 's1', title: 'Alpha', status: 'waiting_user' }) }, { session: chat({ id: 's2', title: 'Beta', status: 'idle' }) }] },
      'GET /sessions/unified?origin=external': { body: [] },
      'GET /terminals': { body: { items: [] } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    const alpha = (await screen.findByText('Alpha')).closest('div.group\\/row') as HTMLElement
    const beta = (await screen.findByText('Beta')).closest('div.group\\/row') as HTMLElement
    expect(within(alpha).getByTestId('running-tag')).toHaveTextContent('À répondre')
    expect(within(beta).getByTestId('idle-tag')).toHaveTextContent('Inactif')
    expect(within(beta).queryByTestId('running-tag')).toBeNull()
  })

  it('shows the sub-agent badge on the collapsed rail too', async () => {
    localStorage.setItem('aidp-studio.sidebar', 'collapsed')
    mockApi({
      'GET /projects': { body: projects },
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': { body: [{ session: chat({ id: 's1', title: 'Alpha', activeSubagents: 3 }) }] },
      'GET /sessions/unified?origin=external': { body: [] },
      'GET /terminals': { body: { items: [] } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByTestId('subagent-badge')).toHaveTextContent('3')
  })

  it('shows a hover card after a short delay, and closes it on click', async () => {
    mockApi({
      'GET /projects': { body: projects },
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': { body: [{ session: chat({ id: 's1', title: 'Alpha très long titre', projectId: 'p1', provider: 'claude', model: 'opus', workspace: { kind: 'worktree', path: 'C:/w', branch: 'feat/x' } }) }] },
      'GET /sessions/unified?origin=external': { body: [] },
      'GET /terminals': { body: { items: [] } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    const row = (await screen.findByText('Alpha très long titre')).closest('div.group\\/row') as HTMLElement
    vi.useFakeTimers()
    try {
      fireEvent.mouseEnter(row)
      expect(screen.queryByTestId('session-hover')).toBeNull()
      act(() => {
        vi.advanceTimersByTime(260)
      })
      const card = screen.getByTestId('session-hover')
      expect(card).toHaveClass('pointer-events-none')
      for (const text of ['En cours', 'Pixelhood', 'feat/x', 'opus']) expect(within(card).getByText(new RegExp(text))).toBeInTheDocument()
      fireEvent.click(row.querySelector('button')!)
      expect(screen.queryByTestId('session-hover')).toBeNull()
    } finally {
      vi.useRealTimers()
    }
  })

  it('shows formatted model and branch instead of provider on chat rows, keeps remote, and shows gitBranch for past sessions', async () => {
    localStorage.setItem('aidp-studio.uiPrefs', JSON.stringify({ sessionGroupMode: 'status', collapsedSections: { external: false }, externalSources: ['hermes'] }))
    resetUiPrefs()
    mockApi({
      'GET /projects': { body: projects },
      'GET /remote-sessions': { body: [{ id: 'r1', name: 'Remote run', status: 'running', updatedAt: '2026-11-06T10:00:00Z' }] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': {
        body: [
          { session: chat({ id: 's1', title: 'Alpha', provider: 'hermes-claude', model: 'claude-sonnet-5-5', workspace: { kind: 'worktree', path: 'C:/w', branch: 'feat/sidebar' } }) },
        ],
      },
      'GET /sessions/unified?origin=external': {
        body: [
          { provider: 'hermes', id: 'ext1', cwd: 'C:/p', firstPrompt: 'Past prompt', modified: '2026-11-05T10:00:00Z', gitBranch: 'fix/old' },
        ],
      },
      'GET /terminals': { body: { items: [] } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    const alpha = (await screen.findByText('Alpha')).closest('div.group\\/row') as HTMLElement
    expect(within(alpha).getByText('Sonnet 5.5 · feat/sidebar')).toBeInTheDocument()
    expect(within(alpha).queryByText('Hermes')).toBeNull()
    const remote = (await screen.findByText('Remote run')).closest('div.group\\/row') as HTMLElement
    expect(within(remote).getByText('remote')).toBeInTheDocument()
    const ext = await screen.findByText('Past prompt')
    expect(within(ext.closest('button')!).getByText('fix/old')).toBeInTheDocument()
  })

  it('lists the workflow sessions with their ticket, stage and branch, and filters by kind', async () => {
    const run = chat({ id: 'w1', title: '20261222-1 / executor', target: 'GH-827', model: 'medium', origin: { kind: 'run', ref: '20261222-1', label: 'executor' }, workspace: { kind: 'path', path: 'W:/wt', branch: 'feat/GH-827' } })
    mockApi({
      'GET /projects': { body: projects },
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': {
        body: [{ session: chat({ id: 's1', title: 'Alpha', origin: { kind: 'studio-chat' } }) }, { session: run }],
      },
      'GET /sessions/unified?origin=external': { body: [] },
      'GET /terminals': { body: { items: [] } },
      'PATCH /ui-prefs': { body: {} },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    const row = (await screen.findByText('GH-827 · executor')).closest('div.group\\/row') as HTMLElement
    expect(within(row).getByText('Medium · feat/GH-827')).toBeInTheDocument()
    expect(within(row).getByRole('img', { name: 'Session de workflow' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Chats' }))
    expect(screen.queryByText('GH-827 · executor')).toBeNull()
    expect(screen.getByText('Alpha')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Workflows' }))
    expect(screen.queryByText('Alpha')).toBeNull()
    expect(screen.getByText('GH-827 · executor')).toBeInTheDocument()
    expect(getUiPrefs().sessionKind).toBe('workflows')
  })

  it('renames a daemon session from menu and double-click, rejects empty, and ignores remote', async () => {
    localStorage.setItem('aidp-studio-sessions-meta', JSON.stringify({ s1: { title: 'Vieux local' } }))
    const calls = mockApi({
      'GET /projects': { body: projects },
      'GET /remote-sessions': { body: [{ id: 'r1', name: 'Remote run', status: 'running', updatedAt: '2026-11-06T10:00:00Z' }] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': { body: [{ session: chat({ id: 's1', title: 'Alpha' }) }] },
      'GET /sessions/unified?origin=external': { body: [] },
      'GET /terminals': { body: { items: [] } },
      'PATCH /sessions/s1': { body: { id: 's1', title: 'Nouveau' } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByText('Alpha')).toBeInTheDocument()
    expect(screen.queryByText('Vieux local')).toBeNull()

    fireEvent.contextMenu(screen.getByText('Alpha'))
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Renommer' }))
    const emptyInput = screen.getByLabelText('Renommer la session')
    fireEvent.change(emptyInput, { target: { value: '   ' } })
    fireEvent.keyDown(emptyInput, { key: 'Enter' })
    expect(calls.filter((call) => call.method === 'PATCH')).toHaveLength(0)

    fireEvent.doubleClick(screen.getByText('Alpha'))
    const input = screen.getByLabelText('Renommer la session')
    fireEvent.change(input, { target: { value: '  Nouveau  ' } })
    fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(calls.find((call) => call.method === 'PATCH' && call.path === '/sessions/s1')?.body).toEqual({ title: 'Nouveau' }))

    fireEvent.doubleClick(screen.getByText('Remote run'))
    expect(screen.queryByLabelText('Renommer la session')).toBeNull()
  })
})
