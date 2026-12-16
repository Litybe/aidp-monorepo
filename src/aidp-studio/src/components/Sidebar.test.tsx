import { fireEvent, screen, within } from '@testing-library/react'
import { beforeEach, describe, expect, it } from 'vitest'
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
    'GET /sessions/unified?origin=studio-chat': { body: [{ session: chat({ id: 's1', title: 'Alpha', projectId: 'p1' }) }, { session: chat({ id: 's2', title: 'Beta', projectId: 'p2' }) }] },
    'GET /sessions/unified?origin=external': { body: [] },
    'GET /terminals': { body: { items: [] } },
  })
  renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
}

beforeEach(() => {
  localStorage.clear()
  resetUiPrefs()
})

describe('Sidebar', () => {
  it('shows Accueil, Board, Nouvelle discussion, then hides the other pages behind « Plus d\'options »', async () => {
    setup()
    const nav = await screen.findByRole('navigation', { name: 'Navigation' })
    expect(within(nav).getByRole('link', { name: 'Accueil' })).toBeInTheDocument()
    expect(within(nav).getByRole('link', { name: 'Board' })).toBeInTheDocument()
    expect(within(nav).getByRole('button', { name: 'Nouvelle discussion' })).toBeInTheDocument()
    expect(within(nav).queryByRole('link', { name: 'Inbox' })).toBeNull()
    const more = within(nav).getByRole('button', { name: "Plus d'options" })
    fireEvent.click(more)
    for (const label of ['Inbox', 'Agents', 'Unity', 'Art', 'Mémoire', 'Budget', 'Sessions', 'Recherche', 'Réglages']) {
      expect(within(nav).getAllByRole('link', { name: new RegExp(label) }).length).toBeGreaterThan(0)
    }
    fireEvent.click(more)
    expect(within(nav).queryByRole('link', { name: 'Inbox' })).toBeNull()
  })

  it('groups by project, reorders projects and keeps the choice', async () => {
    setup()
    await screen.findByText('Alpha')
    fireEvent.click(screen.getByRole('button', { name: 'Par projet' }))
    expect(getUiPrefs().sessionGroupMode).toBe('project')
    fireEvent.click(await screen.findByRole('button', { name: 'Descendre le projet Pixelhood' }))
    expect(getUiPrefs().projectOrder).toEqual(['p2', 'p1'])
    const titles = screen.getAllByText(/^(Alpha|Beta)$/).map((node) => node.textContent)
    expect(titles).toEqual(['Beta', 'Alpha'])
  })

  it('sets the colour and the icon of a session', async () => {
    setup()
    await screen.findByText('Alpha')
    fireEvent.click(screen.getByRole('button', { name: 'Apparence de Alpha' }))
    fireEvent.click(screen.getByRole('button', { name: 'Couleur rose' }))
    fireEvent.click(screen.getByRole('button', { name: 'Icône bolt' }))
    expect(getUiPrefs().sessionAppearance['s1']).toEqual({ color: 'rose', icon: 'bolt' })
  })
})
