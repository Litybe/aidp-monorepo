import { fireEvent, screen, waitFor } from '@testing-library/react'
import { mockApi, renderPage } from '../../test/harness'
import NewConversationDialog from './NewConversationDialog'

const MANUAL = ['default', 'acceptEdits', 'plan', 'auto', 'dontAsk']
const defaultsOf = (provider: string, tiers: string[], modes = MANUAL) => ({
  body: { provider, models: [], permissionModes: modes, permissionMode: modes[0], tiers },
})

const base = {
  'GET /sessions/launch-defaults': defaultsOf('claude', []),
  'GET /projects': { body: [{ id: 'p1', name: 'Pixelhood', path: 'C:/p', runsCount: 0 }] },
  'GET /github/repos': { body: [{ nameWithOwner: 'acme/web', name: 'web', isPrivate: false, updatedAt: '' }] },
  'GET /settings/providers': { body: { default: 'claude', providers: [] } },
}

const fill = async () => {
  renderPage(() => <NewConversationDialog onClose={() => {}} />, { pattern: '/sessions', url: '/sessions' })
  const select = (await screen.findByText('Projet')).parentElement?.querySelector('select') as HTMLSelectElement
  await screen.findByRole('option', { name: 'Pixelhood' })
  fireEvent.change(select, { target: { value: 'p1' } })
  fireEvent.change(document.querySelector('textarea') as HTMLTextAreaElement, { target: { value: 'Salut' } })
  fireEvent.change(screen.getByLabelText('Branche du worktree'), { target: { value: 'session/x' } })
  fireEvent.click(screen.getByRole('button', { name: 'Démarrer' }))
}

beforeEach(() => window.localStorage.clear())

describe('NewConversationDialog worktree', () => {
  it('launches on hermes with the chosen tier, auto mode and a worktree, and remembers the choice', async () => {
    const calls = mockApi({
      ...base,
      'GET /settings/providers': {
        body: {
          default: 'claude',
          tiers: ['low', 'medium', 'high', 'fabulous'],
          providers: [
            { id: 'claude', runner: 'claude', models: {}, found: true, sessionPickable: true, cooldownUntil: null, unavailableReason: null },
            { id: 'hermes', runner: 'hermes', models: {}, found: true, sessionPickable: true, cooldownUntil: null, unavailableReason: null },
          ],
        },
      },
      'GET /sessions/launch-defaults?provider=hermes': defaultsOf('hermes', ['low', 'medium', 'high', 'fabulous'], ['bypass']),
      'POST /worktrees/create': { body: { path: 'C:/p/wt', branch: 'session/x' } },
      'POST /sessions': { body: { id: 's9', status: 'running' } },
    })
    renderPage(() => <NewConversationDialog onClose={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    const select = (await screen.findByText('Projet')).parentElement?.querySelector('select') as HTMLSelectElement
    await screen.findByRole('option', { name: 'Pixelhood' })
    fireEvent.change(select, { target: { value: 'p1' } })
    fireEvent.change(await screen.findByLabelText('Niveau'), { target: { value: 'high' } })
    fireEvent.click(screen.getByRole('button', { name: 'Review PR' }))
    fireEvent.click(screen.getByRole('button', { name: 'Démarrer' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    const body = calls.find((call) => call.path === '/sessions')?.body
    expect(body).toMatchObject({ projectId: 'p1', provider: 'hermes', model: 'high', permissionMode: 'bypass', prompt: 'Fais la review de la PR #', workspace: { kind: 'path', path: 'C:/p/wt' } })
    expect(JSON.parse(window.localStorage.getItem('aidp.quickLaunch') ?? '{}')).toMatchObject({ projectId: 'p1', providerId: 'hermes', tier: 'high', worktree: true })
  })

  it('creates the worktree, then starts the session in its path', async () => {
    const calls = mockApi({
      ...base,
      'POST /worktrees/create': { body: { path: 'C:/p/.aidp/branch-worktrees/session-x', branch: 'session/x' } },
      'POST /sessions': { body: { id: 's9', status: 'running' } },
    })
    await fill()
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    const posts = calls.filter((call) => call.method === 'POST')
    expect(posts.map((call) => call.path)).toEqual(['/worktrees/create', '/sessions'])
    expect(posts[0]?.body).toEqual({ path: 'C:/p', branch: 'session/x' })
    expect(posts[1]?.body).toMatchObject({ workspace: { kind: 'path', path: 'C:/p/.aidp/branch-worktrees/session-x' } })
  })

  it('shows a worktree error and does not start the session', async () => {
    const calls = mockApi({ ...base, 'POST /worktrees/create': { status: 400, body: { error: 'invalid branch name: session/x' } } })
    await fill()
    expect(await screen.findByRole('alert')).toHaveTextContent('invalid branch name')
    expect(calls.some((call) => call.path === '/sessions')).toBe(false)
  })

  it('clones a GitHub repo first, then uses its id and path', async () => {
    const calls = mockApi({
      ...base,
      'POST /projects/clone': { body: { id: 'p2', name: 'web', path: 'C:/clones/web', runsCount: 0 } },
      'POST /worktrees/create': { body: { path: 'C:/clones/web/wt', branch: 'session/x' } },
      'POST /sessions': { body: { id: 's9', status: 'running' } },
    })
    renderPage(() => <NewConversationDialog onClose={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    const select = (await screen.findByText('Projet')).parentElement?.querySelector('select') as HTMLSelectElement
    await screen.findByRole('option', { name: 'acme/web' })
    fireEvent.change(select, { target: { value: 'g:acme/web' } })
    fireEvent.change(document.querySelector('textarea') as HTMLTextAreaElement, { target: { value: 'Salut' } })
      fireEvent.change(screen.getByLabelText('Branche du worktree'), { target: { value: 'session/x' } })
    fireEvent.click(screen.getByRole('button', { name: 'Démarrer' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    const posts = calls.filter((call) => call.method === 'POST')
    expect(posts.map((call) => call.path)).toEqual(['/projects/clone', '/worktrees/create', '/sessions'])
    expect(posts[0]?.body).toEqual({ repo: 'acme/web' })
    expect(posts[1]?.body).toEqual({ path: 'C:/clones/web', branch: 'session/x' })
    expect(posts[2]?.body).toMatchObject({ projectId: 'p2' })
  })

  const twoProviders = {
    default: 'claude',
    tiers: ['low', 'medium', 'high'],
    providers: [
      { id: 'claude', runner: 'claude', models: { low: 'a', high: 'b' }, found: true, sessionPickable: true, cooldownUntil: null, unavailableReason: null },
      { id: 'hermes', runner: 'hermes', models: {}, found: true, sessionPickable: true, cooldownUntil: null, unavailableReason: null },
    ],
  }

  it('drops a remembered project that no longer exists', async () => {
    window.localStorage.setItem('aidp.quickLaunch', JSON.stringify({ projectId: 'gone' }))
    mockApi({ ...base })
    renderPage(() => <NewConversationDialog onClose={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    await screen.findByRole('option', { name: 'Pixelhood' })
    const select = screen.getByText('Projet').parentElement?.querySelector('select') as HTMLSelectElement
    expect(select.value).toBe('')
    fireEvent.change(document.querySelector('textarea') as HTMLTextAreaElement, { target: { value: 'Salut' } })
    expect(screen.getByRole('button', { name: 'Démarrer' })).toBeDisabled()
  })

  it('sends no provider when "Par défaut" is chosen, and only the tiers of the chosen provider', async () => {
    const calls = mockApi({
      ...base,
      'GET /settings/providers': { body: twoProviders },
      'GET /sessions/launch-defaults?provider=claude': defaultsOf('claude', ['low', 'high']),
      'GET /sessions/launch-defaults?provider=hermes': defaultsOf('hermes', ['low', 'medium', 'high'], ['bypass']),
      'POST /worktrees/create': { body: { path: 'C:/p/wt', branch: 'session/x' } },
      'POST /sessions': { body: { id: 's9', status: 'running' } },
    })
    renderPage(() => <NewConversationDialog onClose={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    const provider = (await screen.findByText('Fournisseur')).parentElement?.querySelector('select') as HTMLSelectElement
    await waitFor(() => expect(provider.value).toBe('hermes'))
    expect(screen.getAllByRole('option', { name: 'medium' })).toHaveLength(1)
    fireEvent.change(provider, { target: { value: 'claude' } })
    expect(await screen.findByRole('option', { name: 'high' })).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByRole('option', { name: 'medium' })).toBeNull())
    fireEvent.change(provider, { target: { value: '' } })
    const select = screen.getByText('Projet').parentElement?.querySelector('select') as HTMLSelectElement
    await screen.findByRole('option', { name: 'Pixelhood' })
    fireEvent.change(select, { target: { value: 'p1' } })
    fireEvent.change(document.querySelector('textarea') as HTMLTextAreaElement, { target: { value: 'Salut' } })
    fireEvent.change(screen.getByLabelText('Branche du worktree'), { target: { value: 'session/x' } })
    fireEvent.click(screen.getByRole('button', { name: 'Démarrer' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    expect(calls.find((call) => call.path === '/sessions')?.body).not.toHaveProperty('provider')
  })

  it('offers Plan/Build toggle at creation and disables Plan when provider lacks it (S3)', async () => {
    const calls = mockApi({
      ...base,
      'GET /settings/providers': { body: twoProviders },
      'GET /sessions/launch-defaults?provider=claude': defaultsOf('claude', ['low']),
      'GET /sessions/launch-defaults?provider=hermes': defaultsOf('hermes', ['low'], ['bypass']),
      'POST /worktrees/create': { body: { path: 'C:/p/wt', branch: 'session/x' } },
      'POST /sessions': { body: { id: 's9', status: 'running' } },
    })
    renderPage(() => <NewConversationDialog onClose={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    const provider = (await screen.findByText('Fournisseur')).parentElement?.querySelector('select') as HTMLSelectElement
    await waitFor(() => expect(provider.value).toBe('hermes'))
    expect(screen.getByRole('button', { name: 'Plan' })).toBeDisabled()
    fireEvent.change(provider, { target: { value: 'claude' } })
    const planBtn = await screen.findByRole('button', { name: 'Plan' })
    await waitFor(() => expect(planBtn).not.toBeDisabled())
    fireEvent.click(planBtn)
    const select = screen.getByText('Projet').parentElement?.querySelector('select') as HTMLSelectElement
    await screen.findByRole('option', { name: 'Pixelhood' })
    fireEvent.change(select, { target: { value: 'p1' } })
    fireEvent.change(document.querySelector('textarea') as HTMLTextAreaElement, { target: { value: 'Propose un plan' } })
    fireEvent.change(screen.getByLabelText('Branche du worktree'), { target: { value: 'session/x' } })
    fireEvent.click(screen.getByRole('button', { name: 'Démarrer' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    expect(calls.find((call) => call.path === '/sessions')?.body).toMatchObject({ permissionMode: 'plan' })
  })
})
