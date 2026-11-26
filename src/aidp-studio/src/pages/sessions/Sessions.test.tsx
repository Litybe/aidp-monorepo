import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import { clearToken, setToken } from '../../api/auth'
import type { AskQuestion, SessionInfo } from '../../api/types'
import { mockApi, renderPage } from '../../test/harness'
import { linesOfEvent } from '../issue/stream'
import NewSessionDialog, { startBody } from './NewSessionDialog'
import SessionPage, { permissionOf } from './SessionPage'
import SessionsPage from './SessionsPage'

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
    expect(permissionOf([ask('Quel style ?')])).toBeNull()
  })
})

describe('startBody', () => {
  it('sends the project, the trimmed prompt and a ui origin, nothing else', () => {
    expect(startBody('p1', '  Bonjour  ')).toEqual({ projectId: 'p1', prompt: 'Bonjour', origin: { kind: 'ui' } })
  })
})

const project = { id: 'p1', name: 'Pixelhood', path: 'C:/p', runsCount: 0 }
const session = (over: Partial<SessionInfo>): SessionInfo => ({ id: 's1', status: 'running', title: 'Première', startedAt: '2026-11-06T10:00:00Z', ...over })

describe('SessionsPage', () => {
  it('lists the sessions of the project and starts one, showing a refusal', async () => {
    const calls = mockApi({
      'GET /projects': { body: [project] },
      'GET /sessions?projectId=p1&limit=50': { body: [session({}), session({ id: 's2', title: 'Seconde', status: 'done' })] },
      'POST /sessions': { status: 404, body: { error: 'project not found' } },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByRole('link', { name: /Première/ })).toHaveAttribute('href', '/sessions/s1')
    expect(screen.getByRole('link', { name: /Seconde/ })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Nouvelle session' }))
    const send = await screen.findByRole('button', { name: 'Démarrer' })
    expect(send).toBeDisabled()
    fireEvent.change(await screen.findByLabelText('Message'), { target: { value: 'Salut' } })
    fireEvent.click(send)
    expect(await screen.findByRole('alert')).toHaveTextContent('project not found')
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({ projectId: 'p1', prompt: 'Salut', origin: { kind: 'ui' } })
  })
})

describe('NewSessionDialog', () => {
  it('opens the session it started', async () => {
    mockApi({ 'POST /sessions': { body: { id: 's9', status: 'running' } } })
    renderPage(() => <NewSessionDialog projectId="p1" projectName="Pixelhood" onClose={() => {}} />)
    fireEvent.change(await screen.findByLabelText('Message'), { target: { value: 'Salut' } })
    fireEvent.click(screen.getByRole('button', { name: 'Démarrer' }))
    expect(await screen.findByText('/sessions/$id')).toBeInTheDocument()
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
})
