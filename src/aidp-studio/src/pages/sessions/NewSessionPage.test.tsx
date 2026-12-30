import { fireEvent, screen, waitFor } from '@testing-library/react'
import { mockApi, renderPage } from '../../test/harness'
import { queueComposerDraft } from '../unity/unityConsole'
import { NEW_SESSION_DRAFT, sessionBranch } from './newSession'
import NewSessionPage from './NewSessionPage'

const MANUAL = ['default', 'acceptEdits', 'plan']
const defaultsOf = (provider: string, modes = MANUAL) => ({
  body: { provider, models: [{ id: 'opus', label: 'Opus', efforts: ['low', 'high'], defaultEffort: 'high' }], permissionModes: modes, permissionMode: modes[0], tiers: [] },
})
const provider = (id: string) => ({ id, runner: id, models: {}, found: true, sessionPickable: true, cooldownUntil: null, unavailableReason: null })

const base = {
  'GET /sessions/launch-defaults': defaultsOf('claude'),
  'GET /sessions/launch-defaults?provider=hermes': defaultsOf('hermes', ['bypass']),
  'GET /projects': { body: [{ id: 'p1', name: 'Pixelhood', path: 'C:/p', runsCount: 0 }, { id: 'p2', name: 'Outils', path: 'C:/o', runsCount: 0 }] },
  'GET /github/repos': { body: [{ nameWithOwner: 'acme/web', name: 'web', isPrivate: false, updatedAt: '' }] },
  'GET /settings/providers': { body: { default: 'claude', providers: [] } },
  'GET /git/branches?path=C%3A%2Fp': { body: { isRepo: true, current: 'main', branches: ['main', 'feat/x'] } },
  'POST /worktrees/create': { body: { path: 'C:/p/wt', branch: 'session/x' } },
  'POST /sessions': { body: { id: 's9', status: 'running' } },
}

const open = (search = '') => renderPage(NewSessionPage, { pattern: '/sessions/new', url: `/sessions/new${search}` })
const write = async (text = 'Salut') => {
  await waitFor(() => expect(screen.getByRole('button', { name: 'Projet' })).not.toHaveTextContent('Choisir'))
  await screen.findByRole('button', { name: 'Permissions' })
  fireEvent.change(screen.getByLabelText('Premier message'), { target: { value: text } })
}
const send = async () => {
  await waitFor(() => expect(screen.getByRole('button', { name: 'Envoyer' })).toBeEnabled())
  fireEvent.click(screen.getByRole('button', { name: 'Envoyer' }))
}
const pick = (menu: string, name: string) => {
  fireEvent.click(screen.getByRole('button', { name: menu }))
  fireEvent.click(screen.getByRole('button', { name }))
}

beforeEach(() => {
  window.localStorage.clear()
  window.sessionStorage.clear()
})

describe('NewSessionPage', () => {
  it('creates nothing until the first message, then the worktree and the session, and opens the chat', async () => {
    const calls = mockApi(base)
    open()
    await write()
    expect(calls.some((call) => call.method === 'POST')).toBe(false)
    await send()
    expect(await screen.findByText('/sessions/$id')).toBeInTheDocument()
    const posts = calls.filter((call) => call.method === 'POST')
    expect(posts.map((call) => call.path)).toEqual(['/worktrees/create', '/sessions'])
    expect(posts[0]?.body).toEqual({ path: 'C:/p', branch: expect.stringMatching(/^session\/\d{8}-\d{6}$/) as unknown })
    expect(posts[1]?.body).toMatchObject({ projectId: 'p1', prompt: 'Salut', permissionMode: 'default', workspace: { kind: 'path', path: 'C:/p/wt' } })
    expect(posts[1]?.body).not.toHaveProperty('provider')
  })

  it('sends the chosen base branch, permission, model and effort, and remembers the last launch', async () => {
    const calls = mockApi(base)
    open()
    await write()
    fireEvent.click(screen.getByRole('button', { name: 'Worktree et branches' }))
    fireEvent.click(await screen.findByRole('button', { name: 'feat/x' }))
    pick('Permissions', 'Accepter les éditions')
    pick("Changer de modèle et d'effort", 'Opus')
    fireEvent.click(screen.getByRole('button', { name: "Changer de modèle et d'effort" }))
    fireEvent.change(screen.getByRole('slider', { name: 'Effort' }), { target: { value: '0' } })
    fireEvent.pointerUp(screen.getByRole('slider', { name: 'Effort' }))
    await send()
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    expect(calls.find((call) => call.path === '/worktrees/create')?.body).toMatchObject({ base: 'feat/x' })
    expect(calls.find((call) => call.path === '/sessions')?.body).toMatchObject({ permissionMode: 'acceptEdits', model: 'opus', effort: 'low' })
    await waitFor(() => expect(JSON.parse(window.localStorage.getItem('aidp.quickLaunch') ?? '{}')).toMatchObject({ projectId: 'p1', model: 'opus', effort: 'low', mode: 'acceptEdits', worktree: true }))
  })

  it('starts from the default branch unless told otherwise, and names the branch as typed', async () => {
    const calls = mockApi({ ...base, 'GET /git/branches?path=C%3A%2Fp': { body: { isRepo: true, current: 'work', branches: ['work', 'main'], remoteBranches: ['old'], defaultBranch: 'main' } } })
    open()
    await write()
    fireEvent.click(screen.getByRole('button', { name: 'Worktree et branches' }))
    expect(await screen.findByRole('button', { name: /^main/ })).toHaveAttribute('aria-pressed', 'true')
    const name = screen.getByLabelText('Nom de la branche (facultatif)')
    fireEvent.change(name, { target: { value: 'old' } })
    expect(screen.getByText(/existe déjà/)).toBeInTheDocument()
    fireEvent.change(name, { target: { value: ' feat/slider ' } })
    expect(screen.queryByText(/existe déjà/)).toBeNull()
    await send()
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    expect(calls.find((call) => call.path === '/worktrees/create')?.body).toEqual({ path: 'C:/p', branch: 'feat/slider' })
  })

  it('asks the daemon for a fresh model list and shows it', async () => {
    let fresh = false
    const list = (id: string) => ({ body: { ...defaultsOf('claude').body, models: [{ id, label: id, efforts: [] }] } })
    const calls = mockApi({
      ...base,
      'GET /sessions/launch-defaults': () => list(fresh ? 'nouveau' : 'ancien'),
      'GET /sessions/launch-defaults?refresh=1': () => {
        fresh = true
        return list('nouveau')
      },
    })
    open()
    await write()
    fireEvent.click(screen.getByRole('button', { name: "Changer de modèle et d'effort" }))
    fireEvent.click(screen.getByRole('button', { name: 'Actualiser la liste des modèles' }))
    expect(await screen.findByRole('button', { name: 'nouveau' })).toBeInTheDocument()
    expect(calls.filter((call) => call.path.endsWith('refresh=1'))).toHaveLength(1)
  })

  it('starts on hermes when it is there, and hides the permissions when there is one mode', async () => {
    const calls = mockApi({ ...base, 'GET /settings/providers': { body: { default: 'claude', providers: [provider('claude'), provider('hermes')] } } })
    open()
    fireEvent.change(await screen.findByLabelText('Premier message'), { target: { value: 'Salut' } })
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions/launch-defaults?provider=hermes')).toBe(true))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Permissions' })).toBeNull())
    await waitFor(() => expect(screen.getByRole('button', { name: 'Envoyer' })).toBeEnabled())
    await send()
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    expect(calls.find((call) => call.path === '/sessions')?.body).toMatchObject({ provider: 'hermes', permissionMode: 'bypass' })
  })

  it('works in the project folder without a worktree', async () => {
    const calls = mockApi(base)
    open()
    await write()
    fireEvent.click(screen.getByRole('button', { name: 'Worktree et branches' }))
    fireEvent.click(screen.getByRole('switch', { name: 'Nouveau worktree' }))
    await send()
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    expect(calls.some((call) => call.path === '/worktrees/create')).toBe(false)
    expect(calls.find((call) => call.path === '/sessions')?.body).not.toHaveProperty('workspace')
  })

  it('keeps the message when the launch fails, and does not create the worktree twice', async () => {
    let refused = true
    const calls = mockApi({ ...base, 'POST /sessions': () => (refused ? { status: 500, body: { error: 'boom' } } : { body: { id: 's9', status: 'running' } }) })
    open()
    await write()
    await send()
    expect(await screen.findByRole('alert')).toHaveTextContent('boom')
    await waitFor(() => expect(screen.getByLabelText('Premier message')).toHaveValue('Salut'))
    refused = false
    fireEvent.click(screen.getByRole('button', { name: 'Réessayer' }))
    expect(await screen.findByText('/sessions/$id')).toBeInTheDocument()
    expect(calls.filter((call) => call.path === '/worktrees/create')).toHaveLength(1)
  })

  it('sends images and files with the first message', async () => {
    const calls = mockApi(base)
    const { container } = open()
    await write()
    const inputs = container.querySelectorAll('input[type=file]')
    fireEvent.change(inputs[0]!, { target: { files: [new File(['a'], 'a.png', { type: 'image/png' })] } })
    fireEvent.change(inputs[1]!, { target: { files: [new File(['b'], 'b.txt', { type: 'text/plain' })] } })
    await send()
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    expect(calls.find((call) => call.path === '/sessions')?.body).toMatchObject({
      prompt: 'Salut',
      attachments: [{ mediaType: 'image/png', dataBase64: 'YQ==' }],
      files: [{ filename: 'b.txt', dataBase64: 'Yg==' }],
    })
  })

  it('clones a GitHub repo first, then uses its id and path', async () => {
    const calls = mockApi({ ...base, 'POST /projects/clone': { body: { id: 'p3', name: 'web', path: 'C:/clones/web', runsCount: 0 } } })
    open()
    await write()
    fireEvent.click(screen.getByRole('button', { name: 'Projet' }))
    fireEvent.click(await screen.findByRole('button', { name: 'acme/web' }))
    await send()
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    const posts = calls.filter((call) => call.method === 'POST')
    expect(posts.map((call) => call.path)).toEqual(['/projects/clone', '/worktrees/create', '/sessions'])
    expect(posts[1]?.body).toMatchObject({ path: 'C:/clones/web' })
    expect(posts[2]?.body).toMatchObject({ projectId: 'p3' })
  })

  it('retries in the cloned project after a failed launch', async () => {
    let refused = true
    let cloned = false
    const web = { id: 'p3', name: 'web', path: 'C:/clones/web', runsCount: 0 }
    const calls = mockApi({
      ...base,
      'GET /projects': () => ({ body: [...base['GET /projects'].body, ...(cloned ? [web] : [])] }),
      'POST /projects/clone': () => {
        cloned = true
        return { body: web }
      },
      'POST /sessions': () => (refused ? { status: 500, body: { error: 'boom' } } : { body: { id: 's9', status: 'running' } }),
    })
    open()
    await write()
    fireEvent.click(screen.getByRole('button', { name: 'Projet' }))
    fireEvent.click(await screen.findByRole('button', { name: 'acme/web' }))
    await send()
    expect(await screen.findByRole('alert')).toHaveTextContent('boom')
    expect(screen.getByRole('button', { name: 'Projet' })).toHaveTextContent('web')
    refused = false
    await send()
    await waitFor(() => expect(calls.filter((call) => call.path === '/sessions')).toHaveLength(2))
    expect(calls.filter((call) => call.path === '/projects/clone')).toHaveLength(1)
    expect(calls.findLast((call) => call.path === '/sessions')?.body).toMatchObject({ projectId: 'p3' })
    await waitFor(() => expect(JSON.parse(window.localStorage.getItem('aidp.quickLaunch') ?? '{}')).toMatchObject({ projectId: 'p3' }))
  })

  it('does not pin a remembered provider that is unavailable', async () => {
    window.localStorage.setItem('aidp.quickLaunch', JSON.stringify({ providerId: 'hermes' }))
    const calls = mockApi({ ...base, 'GET /settings/providers': { body: { default: 'claude', providers: [{ ...provider('hermes'), unavailableReason: 'quota' }] } } })
    open()
    await write()
    await send()
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    expect(calls.find((call) => call.path === '/sessions')?.body).not.toHaveProperty('provider')
  })

  it('takes its project from the address and its text from a queued draft; a gone remembered project is dropped', async () => {
    window.localStorage.setItem('aidp.quickLaunch', JSON.stringify({ projectId: 'gone' }))
    queueComposerDraft(NEW_SESSION_DRAFT, 'Analyse')
    mockApi(base)
    const first = open('?project=p2')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Projet' })).toHaveTextContent('Outils'))
    expect(screen.getByLabelText('Premier message')).toHaveValue('Analyse')
    first.unmount()
    open()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Projet' })).toHaveTextContent('Pixelhood'))
  })

  it('keeps the unsent message and its attachments after leaving the page, and adds a queued command in front', async () => {
    mockApi(base)
    const first = open()
    await write('à finir')
    fireEvent.paste(screen.getByLabelText('Premier message'), { clipboardData: { files: [new File(['x'], 'capture.png', { type: 'image/png' })] } })
    first.unmount()
    const second = open()
    expect(await screen.findByLabelText('Premier message')).toHaveValue('à finir')
    expect(screen.getByRole('button', { name: 'Retirer capture.png' })).toBeInTheDocument()
    second.unmount()
    queueComposerDraft(NEW_SESSION_DRAFT, '/revue ')
    const third = open()
    expect(await screen.findByLabelText('Premier message')).toHaveValue('/revue à finir')
    third.unmount()
    queueComposerDraft(NEW_SESSION_DRAFT, '/plan ')
    open()
    expect(await screen.findByLabelText('Premier message')).toHaveValue('/plan à finir')
  })

  it('names the branch after the second of the launch', () => {
    expect(sessionBranch(new Date(2026, 0, 2, 3, 4, 5))).toBe('session/20260102-030405')
  })
})
