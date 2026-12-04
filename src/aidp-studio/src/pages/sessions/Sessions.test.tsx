import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import type { RemoteSession } from '../../api/f1queries'
import { clearToken, setToken } from '../../api/auth'
import type { AskQuestion, SessionInfo } from '../../api/types'
import { mockApi, renderPage } from '../../test/harness'
import { linesOfEvent } from '../issue/stream'
import SessionPage, { permissionOf } from './SessionPage'
import SessionsPage from './SessionsPage'
import { SessionStatusPill } from './SessionStatus'
import { isFinal, isLive } from './sessionState'
import { livenessOf } from '../issue/liveness'

const recorded = (event: Record<string, unknown>) => ({ type: 'event', event: { ts: 1, ...event } })

describe('daemon session events', () => {
  it('turns recorded events into conversation lines and skips the noise', () => {
    const kinds = (event: Record<string, unknown>) => linesOfEvent(recorded(event)).map((line) => line.kind)
    expect(kinds({ kind: 'text', text: 'Bonjour' })).toEqual(['text'])
    expect(kinds({ kind: 'user_message', text: 'Salut', attachments: 0 })).toEqual(['user'])
    expect(kinds({ kind: 'tool_use', toolUseId: 't', name: 'Read', input: { file_path: 'a.ts' } })).toEqual(['tool'])
    expect(linesOfEvent(recorded({ kind: 'tool_use', name: 'Read', input: { file_path: 'a.ts' } }))[0]?.text).toBe('Read · a.ts')
    expect(linesOfEvent(recorded({ kind: 'question', questions: [{ question: 'Quel style ?' }] }))[0]?.text).toBe('Quel style ?')
    expect(kinds({ kind: 'turn_end', result: 'ok', isError: false })).toEqual(['result'])
    expect(linesOfEvent(recorded({ kind: 'turn_end', result: 'boom', isError: true }))[0]?.text).toBe('Erreur : boom')
    for (const kind of ['thinking', 'system', 'tool_result', 'raw', 'log', 'user_reply']) expect(kinds({ kind, text: 'x' })).toEqual([])
    expect(linesOfEvent({ type: 'done', status: 'done', exitCode: 0 })[0]?.kind).toBe('done')
  })

  it('keeps a long answer whole where a feed line is cut', () => {
    const text = 'a'.repeat(3000)
    expect(linesOfEvent(recorded({ kind: 'text', text }))[0]?.text).toHaveLength(3000)
  })
})

describe('permissionOf', () => {
  const ask = (question: string): AskQuestion => ({ question, options: [{ label: 'Deny', description: 'Bash\n{}' }, { label: 'Allow', description: 'Bash\n{"command":"ls"}' }] })
  it('recognises the daemon tool permission prompt, not an agent question', () => {
    expect(permissionOf([ask('Allow this Claude action?')])).toEqual({ question: 'Allow this Claude action?', detail: 'Bash\n{"command":"ls"}' })
    expect(permissionOf([ask('Allow this Codex action?')])?.question).toBe('Allow this Codex action?')
    expect(permissionOf([ask('Quel style ?')])).toBeNull()
  })
})

const project = { id: 'p1', name: 'Pixelhood', path: 'C:/p', runsCount: 0 }
const session = (over: Partial<SessionInfo>): SessionInfo => ({ id: 's1', status: 'running', title: 'Première', startedAt: '2026-11-06T10:00:00Z', ...over })
const remote = (over: Partial<RemoteSession>): RemoteSession => ({ id: 'r1', projectId: 'p1', projectName: 'Pixelhood', cwd: 'C:/p', name: 'Alpha', status: 'running', url: 'https://claude.ai/code/x', ...over })

describe('SessionsPage', () => {
  it('groups remote sessions by project, links only those with a url, and stops one', async () => {
    const calls = mockApi({
      'GET /remote-sessions': {
        body: [
          remote({ id: 'r1', name: 'Alpha' }),
          { ...remote({ id: 'r2', name: 'Beta', projectId: 'p2', projectName: 'Autre', status: 'failed', error: 'boom' }), url: undefined },
          remote({ id: 'r3', name: 'Gamma' }),
        ],
      },
      'DELETE /remote-sessions/r1': { body: {} },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    const first = await screen.findByRole('region', { name: 'Pixelhood' })
    expect(within(first).getAllByRole('listitem').map((li) => li.textContent)).toEqual([expect.stringContaining('Alpha'), expect.stringContaining('Gamma')])
    expect(within(first).getAllByRole('link', { name: 'Ouvrir' })[0]).toHaveAttribute('href', 'https://claude.ai/code/x')
    const other = screen.getByRole('region', { name: 'Autre' })
    expect(within(other).queryByRole('link', { name: 'Ouvrir' })).toBeNull()
    expect(within(other).getByText('boom')).toBeInTheDocument()
    fireEvent.click(within(first).getAllByRole('button', { name: 'Arrêter' })[0] as HTMLElement)
    await waitFor(() => expect(calls.some((call) => call.method === 'DELETE' && call.path === '/remote-sessions/r1')).toBe(true))
  })

  it('shows the empty state', async () => {
    mockApi({ 'GET /remote-sessions': { body: [] } })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByText('Aucune session Remote Control.')).toBeInTheDocument()
  })
})

describe('NewSessionDialog', () => {
  const repos = [
    { nameWithOwner: 'me/pixelhood', name: 'pixelhood', isPrivate: false, updatedAt: '', projectId: 'p1' },
    { nameWithOwner: 'me/secret', name: 'secret', isPrivate: true, updatedAt: '' },
  ]
  it('starts a session on a local project with its id only', async () => {
    const calls = mockApi({
      'GET /projects': { body: [project] },
      'GET /github/repos': { status: 500, body: { error: 'gh down' } },
      'GET /remote-sessions': { body: [] },
      'POST /remote-sessions': { body: remote({}) },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    fireEvent.click(await screen.findByRole('button', { name: 'Nouvelle session' }))
    expect(await screen.findByText(/GitHub indisponible/)).toBeInTheDocument()
    fireEvent.click(await screen.findByRole('button', { name: /Pixelhood/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Démarrer' }))
    await waitFor(() => expect(calls.some((call) => call.method === 'POST' && call.path === '/remote-sessions')).toBe(true))
    expect(calls.find((call) => call.path === '/remote-sessions' && call.method === 'POST')?.body).toEqual({ projectId: 'p1' })
  })

  it('clones a GitHub-only repo, then starts the session with the optional name', async () => {
    const calls = mockApi({
      'GET /projects': { body: [project] },
      'GET /github/repos': { body: repos },
      'GET /remote-sessions': { body: [] },
      'POST /projects/clone': { body: { id: 'p9', name: 'secret', path: 'C:/s', runsCount: 0 } },
      'POST /remote-sessions': { body: remote({ projectId: 'p9' }) },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    fireEvent.click(await screen.findByRole('button', { name: 'Nouvelle session' }))
    expect(screen.queryByRole('button', { name: /me\/pixelhood/ })).toBeNull()
    fireEvent.click(await screen.findByRole('button', { name: /me\/secret.*privé/ }))
    fireEvent.change(screen.getByLabelText('Nom de la session (facultatif)'), { target: { value: 'Ma session' } })
    fireEvent.click(screen.getByRole('button', { name: 'Démarrer' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/remote-sessions' && call.method === 'POST')).toBe(true))
    const posts = calls.filter((call) => call.method === 'POST')
    expect(posts.map((call) => call.path)).toEqual(['/projects/clone', '/remote-sessions'])
    expect(posts[0]?.body).toEqual({ repo: 'me/secret' })
    expect(posts[1]?.body).toEqual({ projectId: 'p9', name: 'Ma session' })
  })
})

describe('past provider sessions', () => {
  const past = [
    { id: 'c1', provider: 'claude', cwd: 'C:/p/Pixelhood', firstPrompt: 'Corriger le saut', modified: '2026-11-06T10:00:00Z' },
    { id: 'g1', provider: 'gemini', cwd: 'C:/p/Pixelhood', firstPrompt: 'Ajouter une carte', modified: '2026-11-05T10:00:00Z' },
  ]
  const term = { id: 't9', title: 'x', cwd: 'C:/p/Pixelhood', kind: 'claude', provider: 'claude', providerSessionId: 'c1', alive: true, cols: 80, rows: 24, startedAt: '' }

  it('lists them by folder with a provider pill and resumes one through POST /terminals', async () => {
    const calls = mockApi({
      'GET /remote-sessions': { body: [] },
      'GET /external-sessions': { body: past },
      'GET /terminals': { body: { items: [] } },
      'POST /terminals': { body: { ...term, id: 't2', providerSessionId: 'g1' } },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByRole('heading', { name: 'Pixelhood (2)' })).toBeInTheDocument()
    expect(screen.getByText('gemini')).toBeInTheDocument()
    fireEvent.change(screen.getByLabelText('Rechercher une session passée'), { target: { value: 'carte' } })
    expect(screen.queryByText('Corriger le saut')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Reprendre' }))
    await waitFor(() => expect(calls.some((call) => call.method === 'POST' && call.path === '/terminals')).toBe(true))
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({
      cwd: 'C:/p/Pixelhood',
      title: 'Ajouter une carte',
      kind: 'claude',
      provider: 'gemini',
      providerSessionId: 'g1',
      resume: true,
    })
  })

  it('reuses a live terminal of that session instead of starting another', async () => {
    const calls = mockApi({
      'GET /remote-sessions': { body: [] },
      'GET /external-sessions': { body: past },
      'GET /terminals': { body: { items: [term] } },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    await screen.findByText('Corriger le saut')
    fireEvent.click(screen.getAllByRole('button', { name: 'Reprendre' })[0] as HTMLElement)
    expect(await screen.findByLabelText('Commande terminal')).toBeInTheDocument()
    expect(calls.some((call) => call.method === 'POST')).toBe(false)
  })

  it('shows only the 100 newest, search still covering all', async () => {
    const many = Array.from({ length: 120 }, (_, i) => ({
      id: `m${i}`,
      provider: 'claude',
      cwd: 'C:/p/Pixelhood',
      firstPrompt: `Tâche ${i}`,
      modified: new Date(Date.UTC(2026, 0, 1, 0, i)).toISOString(),
    }))
    mockApi({ 'GET /remote-sessions': { body: [] }, 'GET /external-sessions': { body: many }, 'GET /terminals': { body: { items: [] } } })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByText('100 sessions les plus récentes affichées')).toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: 'Reprendre' })).toHaveLength(100)
    expect(screen.queryByText('Tâche 0')).toBeNull()
    fireEvent.change(screen.getByLabelText('Rechercher une session passée'), { target: { value: 'Tâche 0' } })
    expect(screen.getByText('Tâche 0')).toBeInTheDocument()
    expect(screen.queryByText('100 sessions les plus récentes affichées')).toBeNull()
  })

  it('shows the error when the resume fails', async () => {
    mockApi({
      'GET /remote-sessions': { body: [] },
      'GET /external-sessions': { body: past },
      'GET /terminals': { body: { items: [] } },
      'POST /terminals': { status: 500, body: { error: 'no provider' } },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    await screen.findByText('Corriger le saut')
    fireEvent.click(screen.getAllByRole('button', { name: 'Reprendre' })[0] as HTMLElement)
    expect(await screen.findByRole('alert')).toHaveTextContent('Reprise impossible')
  })
})

describe('SessionPage', () => {
  let push: (frame: unknown) => void
  let streamHeaders: Headers | null
  afterEach(() => {
    vi.unstubAllGlobals()
    clearToken()
  })
  const open = (record: SessionInfo) => {
    const calls = mockApi({
      'GET /sessions/s1': { body: record },
      'POST /sessions/s1/reply': { body: {} },
      'POST /sessions/s1/interrupt': { body: {} },
      'POST /sessions/s1/cancel': { body: {} },
    })
    const base = globalThis.fetch
    const encoder = new TextEncoder()
    let controller: ReadableStreamDefaultController<Uint8Array> | null = null
    const body = new ReadableStream<Uint8Array>({ start: (c) => void (controller = c) })
    push = (frame) => controller?.enqueue(encoder.encode(`data: ${JSON.stringify(frame)}\n\n`))
    streamHeaders = null
    vi.stubGlobal('fetch', (input: string, init?: RequestInit) => {
      if (!String(input).endsWith('/stream')) return base(input, init)
      streamHeaders = new Headers(init?.headers)
      return Promise.resolve(new Response(body, { headers: { 'content-type': 'text/event-stream' } }))
    })
    renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/s1' })
    return calls
  }
  const emit = (frame: unknown) => act(() => push(frame))

  it('sends the UI token in a header to read the stream', async () => {
    setToken('secret', false)
    open(session({}))
    await waitFor(() => expect(streamHeaders?.get('Authorization')).toBe('Bearer secret'))
    expect(streamHeaders?.get('Accept')).toBe('text/event-stream')
  })

  it('shows the prompt and the live stream, replies and interrupts', async () => {
    const calls = open(session({ prompt: 'Salut Claude' }))
    expect(await screen.findByText('Salut Claude')).toBeInTheDocument()
    await waitFor(() => expect(streamHeaders).not.toBeNull())
    emit(recorded({ kind: 'text', text: 'Bonjour !' }))
    expect(await screen.findByText('Bonjour !')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Interrompre' }))
    fireEvent.change(screen.getByLabelText('Message à Claude'), { target: { value: ' Et ensuite ? ' } })
    fireEvent.click(screen.getByRole('button', { name: 'Envoyer' }))
    await waitFor(() => expect(calls.filter((call) => call.method === 'POST')).toHaveLength(2))
    expect(calls.find((call) => call.path === '/sessions/s1/reply')?.body).toEqual({ text: 'Et ensuite ?' })
    expect(calls.some((call) => call.path === '/sessions/s1/interrupt')).toBe(true)
    emit(recorded({ kind: 'turn_end', result: 'Bonjour !', isError: false }))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Interrompre' })).toBeNull())
  })

  it('ends a live session after a confirmation, and offers nothing once it is over', async () => {
    const calls = open(session({}))
    fireEvent.click(await screen.findByRole('button', { name: 'Terminer' }))
    expect(calls.some((call) => call.path === '/sessions/s1/cancel')).toBe(false)
    fireEvent.click(screen.getByRole('button', { name: 'Oui, confirmer' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions/s1/cancel')).toBe(true))
  })

  it('has no Terminer button on a finished session', async () => {
    open(session({ status: 'done' }))
    await screen.findByLabelText('Message à Claude')
    expect(screen.queryByRole('button', { name: 'Terminer' })).toBeNull()
  })

  it('answers a tool permission prompt', async () => {
    const pendingQuestion = {
      toolUseId: 'r1',
      questions: [{ question: 'Allow this Claude action?', options: [{ label: 'Deny', description: 'Bash' }, { label: 'Allow', description: 'Bash\n{"command":"ls"}' }] }],
    }
    const calls = open(session({ pendingQuestion }))
    fireEvent.click(await screen.findByRole('button', { name: 'Autoriser' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions/s1/reply')).toBe(true))
    expect(calls.find((call) => call.path === '/sessions/s1/reply')?.body).toEqual({ answers: { 'Allow this Claude action?': { answer: 'Allow' } } })
  })

  it('locks the reply box once the session is over', async () => {
    open(session({ status: 'done' }))
    expect(await screen.findByLabelText('Message à Claude')).toBeDisabled()
    expect(screen.queryByRole('button', { name: 'Interrompre' })).toBeNull()
  })

  it.each([
    ['waiting_user', false, 'Votre message…'],
    ['starting', true, 'Session en démarrage…'],
    ['cancelling', true, 'Annulation en cours…'],
    ['orphaned', true, 'Session terminée'],
  ])('reply box for %s', async (status, locked, placeholder) => {
    open(session({ status }))
    const box = await screen.findByLabelText('Message à Claude')
    expect(box.hasAttribute('disabled')).toBe(locked)
    expect(box).toHaveAttribute('placeholder', placeholder)
  })
})

describe('session status helpers', () => {
  it('splits live from final, new statuses included', () => {
    for (const status of ['starting', 'running', 'waiting_user', 'cancelling']) expect([status, isLive(status), isFinal(status)]).toEqual([status, true, false])
    for (const status of ['done', 'failed', 'cancelled', 'orphaned']) expect([status, isLive(status), isFinal(status)]).toEqual([status, false, true])
    expect([isLive('queued'), isFinal('queued'), isLive(undefined)]).toEqual([false, false, false])
  })

  it('labels the new statuses', () => {
    render(<>{['starting', 'waiting_user', 'cancelling'].map((status) => <SessionStatusPill key={status} status={status} />)}</>)
    for (const label of ['Démarrage', 'En attente de réponse', 'Annulation…']) expect(screen.getByText(label)).toBeInTheDocument()
  })

  it('reads the new statuses in liveness', () => {
    const live = (status: string) => livenessOf({ status, awaitingReply: false, lastEventAt: null, now: 0 })
    expect([live('starting'), live('waiting_user'), live('cancelling'), live('orphaned'), live('mystery')]).toEqual(['queued', 'awaiting', 'unknown', 'failed', 'unknown'])
  })
})
