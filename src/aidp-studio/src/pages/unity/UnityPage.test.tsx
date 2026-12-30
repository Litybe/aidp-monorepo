import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { UnityIndicator } from '../../components/UnityIndicator'
import type { UnityStatus } from '../../api/types/unity'
import { mockFetch, renderPage } from '../../test/render'
import UnityPage from './UnityPage'
import { unitySummary } from './queries'

const STATUS: UnityStatus = {
  editor: { running: true, pid: 21156, projectPath: 'D:/CLAUDE_UNITY/proj' },
  lock: { held: true, holder: { flowKey: 'f1', ticketKey: 'GH-214', stepId: 'implement', since: '2026-11-06T10:00:00Z' } },
  lastCompile: {
    id: 'c1',
    ok: false,
    errors: [{ file: 'Assets/Player.cs', line: 12, message: 'CS0103: nom introuvable' }],
    warnings: 3,
    durationMs: 8400,
    finishedAt: '2026-11-06T16:00:00Z',
  },
  lastPlaytest: { id: 'p1', passed: true, finishedAt: '2026-11-06T16:10:00Z' },
}

const navigate = vi.fn()
const search = vi.hoisted(() => ({ value: {} as Record<string, string> }))
vi.mock('@tanstack/react-router', () => ({ useNavigate: () => navigate, useSearch: () => search.value }))

afterEach(() => {
  vi.unstubAllGlobals()
  search.value = {}
})

describe('Unity', () => {
  it('summarises the editor and the lock for the top bar', () => {
    expect(unitySummary(STATUS).text).toBe('ouvert, verrou #214')
    expect(unitySummary({ ...STATUS, lock: { held: false, holder: null } }).text).toBe('ouvert')
    expect(unitySummary({ ...STATUS, editor: { running: false, pid: null, projectPath: null } }).text).toBe('fermé')
  })

  it('shows « inconnu » in the top bar while the route is missing, then the lock', async () => {
    mockFetch({})
    const first = renderPage(<UnityIndicator />)
    await waitFor(() => expect(screen.getByText('Unity : inconnu')).toBeInTheDocument())
    first.unmount()
    mockFetch({ 'GET /unity/status': { body: STATUS } })
    renderPage(<UnityIndicator />)
    expect(await screen.findByText('Unity : ouvert, verrou #214')).toBeInTheDocument()
  })

  it('lists the compile errors as file:line and releases the lock only after confirmation', async () => {
    const calls = mockFetch({ 'GET /unity/status': { body: STATUS }, 'POST /unity/lock/release': { body: { ok: true } } })
    renderPage(<UnityPage />)
    expect(await screen.findByText('Assets/Player.cs:12')).toBeInTheDocument()
    expect(screen.getByText('implement')).toBeInTheDocument()
    expect(await screen.findByRole('region', { name: 'Captures du dernier playtest' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Libérer' }))
    expect(calls.some((call) => call.method === 'POST')).toBe(false)
    await userEvent.click(screen.getByRole('button', { name: 'Confirmer la libération' }))
    await waitFor(() => expect(calls.some((call) => call.method === 'POST' && call.path === '/unity/lock/release')).toBe(true))
  })

  it('shows the captures of the latest playtest, GIF first, through the daemon route', async () => {
    mockFetch({
      'GET /unity/status': { body: STATUS },
      'GET /unity/playtest/captures': {
        body: { id: 'p1', passed: true, files: [{ path: 'p1/after dash.png', size: 9, kind: 'png' }, { path: 'p1/p1.gif', size: 90, kind: 'gif' }] },
      },
    })
    renderPage(<UnityPage />)
    const images = await screen.findAllByRole('img', { name: /Capture :/ })
    expect(images.map((img) => img.getAttribute('alt'))).toEqual(['Capture : p1/p1.gif', 'Capture : p1/after dash.png'])
    expect(images[1]).toHaveAttribute('src', '/api/unity/playtest/files/p1/after%20dash.png')
  })

  it('shows a discreet « bientôt disponible » on 404', async () => {
    mockFetch({})
    renderPage(<UnityPage />)
    expect(await screen.findByTestId('coming-soon')).toHaveTextContent('bientôt disponible')
  })

  it('passes ?project= when multiple projects are registered', async () => {
    const calls = mockFetch({
      'GET /projects': { body: [{ id: 'PixelHood', name: 'PixelHood' }, { id: 'Other', name: 'Other' }] },
      'GET /unity/status': { body: STATUS },
    })
    renderPage(<UnityPage />)
    expect(await screen.findByText('Assets/Player.cs:12')).toBeInTheDocument()
    expect(calls.some((c) => c.path === '/unity/status?project=PixelHood')).toBe(true)
  })

  it('opens the tab and the asset a chat card links', async () => {
    search.value = { tab: 'prefabs', path: 'Assets/Prefabs/Hero.prefab' }
    const calls = mockFetch({ 'GET /unity/prefabs': { body: [{ path: 'Assets/Prefabs/Hero.prefab', root_name: 'Hero', is_variant: false, missing_script_count: 0, component_count: 3 }] } })
    renderPage(<UnityPage />)
    expect(screen.getByRole('tab', { name: 'Prefabs' })).toHaveAttribute('aria-selected', 'true')
    await waitFor(() => expect(calls.some((c) => c.path === '/unity/prefab?path=Assets%2FPrefabs%2FHero.prefab')).toBe(true))
  })

  it('filters console entries and queues formatted error into chosen session composer without sending', async () => {
    window.sessionStorage.clear()
    const calls = mockFetch({
      'GET /unity/status': { body: STATUS },
      'GET /unity/console': {
        body: {
          project: 'PixelHood',
          editorLogPath: null,
          entries: [
            { id: 'e1', level: 'error', message: 'NullReferenceException', stack: 'at Player.cs:42', file: 'Assets/Player.cs', line: 42, source: 'editor_log' },
            { id: 'w1', level: 'warning', message: 'Unused variable', stack: null, file: 'Assets/Enemy.cs', line: 10, source: 'editor_log' },
          ],
        },
      },
      'GET /sessions/unified': { body: [{ session: { id: 's-live', title: 'Fix player', status: 'running' } }] },
    })
    renderPage(<UnityPage />)
    expect(await screen.findByText('NullReferenceException')).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Filtrer la console Unity'), 'NullRef')
    expect(screen.queryByText('Unused variable')).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: "Envoyer à l'agent" }))
    expect(window.sessionStorage.getItem('aidp.composerDraft:s-live')).toContain('NullReferenceException')
    expect(navigate).toHaveBeenCalledWith({ to: '/sessions/$id', params: { id: 's-live' } })
    expect(calls.some((c) => c.method === 'POST' && c.path.includes('/reply'))).toBe(false)
  })

  it('draws the health issues 100 at a time', async () => {
    search.value = { tab: 'health' }
    const issues = Array.from({ length: 130 }, (_, i) => ({ kind: 'unused_asset', severity: 'info', path: `Assets/a${i}.png`, guid: `g${i}`, message: 'orphelin', size_bytes: 0 }))
    mockFetch({ 'GET /unity/health': { body: { project_root: 'p', total_assets: 130, summary: { errors: 0, warnings: 0, unused_total: 130, unused_bytes: 0 }, issues } } })
    renderPage(<UnityPage />)
    expect(await screen.findByText('Assets/a99.png')).toBeInTheDocument()
    expect(screen.queryByText('Assets/a100.png')).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Afficher 30 de plus (30 restants)' }))
    expect(screen.getByText('Assets/a129.png')).toBeInTheDocument()
  })
})
