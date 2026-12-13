import { fireEvent, screen } from '@testing-library/react'
import { mockApi, renderPage } from '../../test/harness'
import SearchPage from './SearchPage'

const sampleResponse = {
  query: 'coyote time',
  totalHits: 2,
  totalSessions: 1,
  scannedSessions: 4,
  truncated: false,
  nextOffset: null,
  groups: [
    {
      sessionId: 's1',
      daemonId: 'd1',
      origin: 'studio-chat',
      title: '#412 Saut mural du héros',
      status: 'running',
      provider: 'claude',
      model: 'Sonnet 4.5',
      projectId: 'p1',
      projectName: 'PixelHood',
      cwd: 'D:/Projects/PixelHood',
      modified: new Date().toISOString(),
      messageCount: 41,
      hitCount: 2,
      hits: [
        { role: 'user', excerpt: 'Ajuster le coyote time à 0,1 s.', timestampMs: Date.now() },
        { role: 'tool', excerpt: 'WallJumpTests coyote time failed', timestampMs: Date.now() },
      ],
    },
  ],
  facets: {
    providers: [{ key: 'claude', label: 'claude', count: 2 }],
    projects: [{ key: 'p1', label: 'PixelHood', count: 2 }],
    roles: [
      { key: 'user', label: 'Messages utilisateur', count: 1 },
      { key: 'assistant', label: 'Réponses agent', count: 0 },
      { key: 'tool', label: 'Sorties d’outils', count: 1 },
    ],
  },
}

describe('SearchPage', () => {
  it('renders grouped results with highlighted excerpts and facets', async () => {
    mockApi({
      'GET /terminals': { body: { items: [] } },
      'GET /sessions/search?limit=20': { body: { ...sampleResponse, query: '', totalHits: 0, totalSessions: 0, groups: [] } },
      'GET /sessions/search?q=coyote+time&limit=20': { body: sampleResponse },
    })
    renderPage(SearchPage)
    const input = await screen.findByRole('searchbox', { name: 'Rechercher dans l’historique des sessions' })
    fireEvent.change(input, { target: { value: 'coyote time' } })
    expect(await screen.findByText('#412 Saut mural du héros')).toBeInTheDocument()
    expect(screen.getByText('2 résultats dans 1 session')).toBeInTheDocument()
    expect(screen.getAllByText('coyote').length).toBeGreaterThanOrEqual(2)
    expect(screen.getAllByText('time').length).toBeGreaterThanOrEqual(2)
    expect(screen.getByRole('complementary', { name: 'Filtres de recherche' })).toBeInTheDocument()
  })

  it('shows a clear French message when the daemon returns 404', async () => {
    mockApi({
      'GET /terminals': { body: { items: [] } },
      'GET /sessions/search?q=test&limit=20': { status: 404, body: { error: 'session not found' } },
    })
    renderPage(SearchPage)
    const input = await screen.findByRole('searchbox', { name: 'Rechercher dans l’historique des sessions' })
    fireEvent.change(input, { target: { value: 'test' } })
    expect(await screen.findByText('Recherche indisponible : daemon à mettre à jour')).toBeInTheDocument()
  })
})
