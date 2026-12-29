import { fireEvent, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { mockApi, renderPage } from '../../test/harness'
import { SessionSidePanel } from './SessionSidePanel'

const base = { git: undefined, now: 0, files: [], sessionId: 's1' }
const ELEMENTS = [
  { kind: 'image', target: '/w/shot.png', name: 'shot.png', at: 30 },
  { kind: 'file', target: '/w/notes.md', name: 'notes.md', at: 20 },
  { kind: 'file', target: '/w/main.rs', name: 'main.rs', at: 10 },
  { kind: 'web', target: 'https://example.com/pr/1', name: 'example.com', at: 5 },
]
const routes = {
  'GET /sessions/s1/elements': { body: ELEMENTS },
}
const show = (props: Partial<Parameters<typeof SessionSidePanel>[0]> = {}) => renderPage(() => <SessionSidePanel {...base} tab="details" onTab={() => {}} {...props} />)

afterEach(() => vi.restoreAllMocks())

describe('SessionSidePanel tabs', () => {
  it('switches tabs and says why the terminal is unavailable outside Desk', async () => {
    mockApi(routes)
    const onTab = vi.fn()
    const view = show({ onTab })
    fireEvent.click(await screen.findByRole('tab', { name: 'Terminal' }))
    expect(onTab).toHaveBeenCalledWith('terminal')
    view.unmount()
    renderPage(() => <SessionSidePanel {...base} tab="terminal" onTab={onTab} cwd="C:/p" />)
    expect(await screen.findByText(/uniquement|que dans l'application AIDP Desk/)).toBeInTheDocument()
  })

  it('shows the address bar of the browser tab with Google by default', async () => {
    mockApi(routes)
    renderPage(() => <SessionSidePanel {...base} tab="browser" onTab={() => {}} />)
    expect(await screen.findByLabelText('Adresse')).toHaveValue('https://www.google.com')
  })
})

describe('SessionSidePanel overview', () => {
  it('lists the MCP servers of the session agent, without any automation', async () => {
    mockApi({
      ...routes,
      'GET /agent-tools?cwd=W%3A%2Fp': {
        body: {
          mcpServers: [
            { name: 'sprites', transport: 'stdio', target: 't', agents: [{ agent: 'hermes', state: 'active' }], tools: ['draw', 'export'] },
            { name: 'control', transport: 'stdio', target: 't', agents: [{ agent: 'claude', state: 'active' }] },
          ],
          skills: [],
          commands: [],
        },
      },
    })
    show({ cwd: 'W:/p', session: { id: 's1', status: 'running', provider: 'hermes-claude' }, stream: { model: null, skills: [], agents: 0 } })
    expect(await screen.findByText('sprites')).toBeInTheDocument()
    expect(screen.getByText('2 outils')).toBeInTheDocument()
    expect(screen.queryByText('control')).toBeNull()
    expect(screen.queryByRole('switch')).toBeNull()
    expect(screen.queryByText('Automations')).toBeNull()
    expect(screen.getByRole('link', { name: 'Tout voir →' }).getAttribute('href')).toContain('agent=hermes')
  })

  it.each([
    ['loading', { pending: true }, 'Chargement…'],
    ['unreadable', { status: 500, body: { error: 'cassé' } }, 'Interrupteurs MCP illisibles : cassé'],
  ])('does not show the raw servers as active while the switches are %s', async (_, switches, said) => {
    mockApi({
      ...routes,
      'GET /sessions/s1/mcp': switches,
      'GET /agent-tools?cwd=W%3A%2Fp': { body: { mcpServers: [{ name: 'sprites', transport: 'stdio', target: 't', agents: [{ agent: 'claude', state: 'active' }] }], skills: [], commands: [] } },
    })
    const { queryClient } = show({ cwd: 'W:/p', session: { id: 's1', status: 'running', provider: 'claude' }, stream: { model: null, skills: [], agents: 0 } })
    expect(await screen.findByText(said)).toBeInTheDocument()
    await waitFor(() => expect(queryClient.getQueryCache().findAll().some((query) => query.queryKey.includes('W:/p') && query.state.data)).toBe(true))
    expect(screen.queryByText('sprites')).toBeNull()
  })

  it('switches the hub servers of the session, keeps a forbidden one off and follows the agent', async () => {
    const view = (sprites: boolean, control = false) => ({
      servers: [
        { name: 'sprites', transport: 'stdio', active: sprites, denied: false },
        { name: 'control', transport: 'stdio', active: control, denied: false },
        { name: 'unity-mcp', transport: 'stdio', active: false, denied: true },
      ],
      deniedTools: {},
      hub: true,
    })
    let current = view(false)
    const calls = mockApi({ ...routes, 'GET /sessions/s1/mcp': () => ({ body: current }), 'POST /sessions/s1/mcp': () => ({ body: (current = view(true)) }) })
    const { queryClient } = show({ session: { id: 's1', status: 'running', provider: 'claude' }, stream: { model: null, skills: [], agents: 0 } })
    const sprites = await screen.findByRole('switch', { name: 'sprites pour cette session' })
    expect(screen.getByRole('switch', { name: 'unity-mcp pour cette session' })).toBeDisabled()
    expect(screen.getByText('Interdit dans les lanes (worktrees)')).toBeInTheDocument()
    fireEvent.click(sprites)
    await waitFor(() => expect(sprites).toBeChecked())
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({ server: 'sprites' })
    current = view(true, true)
    await queryClient.invalidateQueries({ queryKey: ['sessions'] })
    await waitFor(() => expect(screen.getByRole('switch', { name: 'control pour cette session' })).toBeChecked())
  })

  it('filters the elements Tout / Fichiers / Web', async () => {
    mockApi(routes)
    show()
    expect(await screen.findByText('main.rs')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /^Web/ }))
    expect(screen.getByText('example.com')).toBeInTheDocument()
    expect(screen.queryByText('main.rs')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: /^Fichiers/ }))
    expect(screen.queryByText('example.com')).toBeNull()
    expect(screen.getByText('notes.md')).toBeInTheDocument()
  })

  it('previews a text file in the panel, and goes back', async () => {
    mockApi({ ...routes, [`GET /sessions/s1/files/text?path=${encodeURIComponent('/w/main.rs')}`]: { text: 'fn main() {}' } })
    show()
    fireEvent.click(await screen.findByRole('button', { name: /main\.rs/ }))
    expect(await screen.findByText('fn main() {}')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Fermer l’aperçu' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Retour à la vue d’ensemble' }))
    expect(await screen.findByText('notes.md')).toBeInTheDocument()
  })

  it('previews an image through the image route', async () => {
    mockApi(routes)
    show()
    fireEvent.click(await screen.findByRole('button', { name: /shot\.png/ }))
    const image = await screen.findByAltText('shot.png')
    expect(image.getAttribute('src')).toContain('/sessions/s1/files?path=')
  })

  it('says why a refused file has no preview', async () => {
    mockApi({ ...routes, [`GET /sessions/s1/files/text?path=${encodeURIComponent('/w/notes.md')}`]: { status: 403, body: { error: 'outside', code: 'forbidden' } } })
    show()
    fireEvent.click(await screen.findByRole('button', { name: /notes\.md/ }))
    expect(await screen.findByRole('alert')).toHaveTextContent('hors des dossiers autorisés')
  })

  it('opens a web element outside the app instead of previewing it', async () => {
    mockApi(routes)
    const open = vi.spyOn(window, 'open').mockReturnValue(null)
    show()
    fireEvent.click(await screen.findByRole('button', { name: /example\.com/ }))
    await waitFor(() => expect(open).toHaveBeenCalledWith('https://example.com/pr/1', '_blank', 'noopener'))
    expect(screen.queryByLabelText(/Aperçu de/)).toBeNull()
  })
})
