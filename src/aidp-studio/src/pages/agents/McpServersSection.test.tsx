import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { mockApi, renderPage } from '../../test/harness'
import { McpServersSection } from './McpServersSection'

afterEach(() => vi.restoreAllMocks())

const stdio = { name: 'github', transport: 'stdio', command: 'npx', args: ['-y', 'gh'], envKeys: ['TOKEN'], headerKeys: [], enabled: true, source: 'workspace' }
const remote = { name: 'docs', transport: 'http', url: 'https://example.com/mcp', envKeys: [], headerKeys: ['Authorization'], enabled: false, source: 'workspace' }

describe('McpServersSection', () => {
  it('lists servers with their transport, target and secret key names', async () => {
    mockApi({ 'GET /mcp/servers': { body: [stdio, remote] } })
    renderPage(McpServersSection, { pattern: '/agents', url: '/agents' })
    const github = (await screen.findByText('github')).closest('li')!
    expect(within(github).getByText('stdio')).toBeInTheDocument()
    expect(within(github).getByText('npx -y gh')).toBeInTheDocument()
    expect(within(github).getByText('clés : TOKEN')).toBeInTheDocument()
    const docs = screen.getByText('docs').closest('li')!
    expect(within(docs).getByText('https://example.com/mcp')).toBeInTheDocument()
    expect(within(docs).getByText('inactif')).toBeInTheDocument()
  })

  it('toggles a server, saves a new one and deletes another', async () => {
    const calls = mockApi({
      'GET /mcp/servers': { body: [stdio] },
      'PUT /mcp/servers/github': { body: stdio },
      'PUT /mcp/servers/fresh': { body: stdio },
      'DELETE /mcp/servers/github': { body: { ok: true } },
    })
    renderPage(McpServersSection, { pattern: '/agents', url: '/agents' })
    await userEvent.click(await screen.findByRole('switch', { name: 'Activer github' }))
    await userEvent.click(screen.getByRole('button', { name: 'Ajouter un serveur' }))
    await userEvent.type(screen.getByLabelText('Nom'), 'bad name')
    await userEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Nom invalide')
    await userEvent.clear(screen.getByLabelText('Nom'))
    await userEvent.type(screen.getByLabelText('Nom'), 'fresh')
    await userEvent.type(screen.getByLabelText('Commande'), 'node')
    await userEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    await userEvent.click(await screen.findByRole('button', { name: 'Supprimer' }))
    const put = (path: string) => calls.find((call) => call.method === 'PUT' && call.path === path)?.body
    expect(put('/mcp/servers/github')).toEqual({ enabled: false })
    expect(put('/mcp/servers/fresh')).toEqual({ transport: 'stdio', command: 'node', args: [], env: {} })
    expect(calls.some((call) => call.method === 'DELETE' && call.path === '/mcp/servers/github')).toBe(true)
  })
})
