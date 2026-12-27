import { formatCount } from '../../lib/format'
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import type { RemoteSession } from '../../api/f1queries'
import { clearToken, setToken } from '../../api/auth'
import type { AskQuestion, SessionInfo } from '../../api/types'
import { resetUiPrefs } from '../../api/uiPrefs'
import { mockApi, renderPage } from '../../test/harness'
import { describeTool, linesOfEvent, modelOfEvent, resultOfEvent, StreamBuffer } from '../issue/stream'
import { Sidebar } from '../../components/Sidebar'
import { permissionOf } from './permission'
import SessionPage from './SessionPage'
import { buildSessionList } from './sessionList'
import { contextLabel } from './SessionDetails'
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
    expect(kinds({ kind: 'turn_end', result: 'ok', isError: false })).toEqual([])
    expect(linesOfEvent(recorded({ kind: 'turn_end', result: 'boom', isError: true }))[0]?.text).toBe('Erreur : boom')
    expect(linesOfEvent(recorded({ kind: 'error', message: 'envoi échoué' }))[0]).toEqual({ kind: 'result', isError: true, text: 'Erreur : envoi échoué' })
    expect(linesOfEvent(recorded({ kind: 'error', text: 'legacy' }))[0]).toEqual({ kind: 'result', isError: true, text: 'Erreur : legacy' })
    expect(linesOfEvent(recorded({ kind: 'error' }))[0]).toEqual({ kind: 'result', isError: true, text: 'Erreur : erreur inconnue' })
    for (const kind of ['thinking', 'system', 'tool_result', 'raw', 'log', 'user_reply']) expect(kinds({ kind, text: 'x' })).toEqual([])
    expect(linesOfEvent({ type: 'done', status: 'done', exitCode: 0 })[0]?.kind).toBe('done')
  })

  it('keeps a long answer whole where a feed line is cut', () => {
    const text = 'a'.repeat(3000)
    expect(linesOfEvent(recorded({ kind: 'text', text }))[0]?.text).toHaveLength(3000)
  })
})

describe('tool calls, skills, sub-agents, model and context', () => {
  it('tells skills and sub-agents from plain tools, whichever provider names them', () => {
    expect(describeTool('Skill', { skill: 'unity-csharp-dev' })).toEqual({ role: 'skill', label: 'unity-csharp-dev' })
    expect(describeTool('skill_view', { name: 'merge-review' })).toEqual({ role: 'skill', label: 'merge-review' })
    expect(describeTool('read_file', { Path: 'C:\\Users\\x\\.claude\\skills\\unity-csharp-dev\\SKILL.md' })).toEqual({ role: 'skill', label: 'unity-csharp-dev' })
    expect(describeTool('Write', { file_path: 'a/skills/x/SKILL.md' }).role).toBe('tool')
    expect(describeTool('Read', { file_path: 'src/a.ts' }).role).toBe('tool')
    expect(describeTool('Task', { subagent_type: 'Explore', model: 'haiku', description: 'Find the page', prompt: 'long' })).toEqual({ role: 'agent', label: 'Explore · haiku · Find the page' })
    expect(describeTool('delegate_task', { tasks: [{ goal: 'Diagnose the lock', context: 'x' }, { goal: 'b' }] })).toEqual({ role: 'agent', label: 'Diagnose the lock · (+1)' })
  })

  it('builds a collapsed line with the call, then pairs the result by tool use id', () => {
    const [line] = linesOfEvent(recorded({ kind: 'tool_use', toolUseId: 't1', name: 'Bash', input: { command: 'ls' }, parentToolUseId: 'p1' }))
    expect(line).toMatchObject({ kind: 'tool', text: 'Bash · ls', parent: 'p1', tool: { id: 't1', name: 'Bash', role: 'tool' } })
    expect(line?.tool?.inputText).toContain('"command": "ls"')
    const skill = linesOfEvent(recorded({ kind: 'tool_use', toolUseId: 't2', name: 'Skill', input: { skill: 'x' } }))[0]
    expect(skill?.text).toBe('Skill · x')
    const buffer = new StreamBuffer()
    buffer.push([line as NonNullable<typeof line>, skill as NonNullable<typeof skill>])
    const done = resultOfEvent(recorded({ kind: 'tool_result', toolUseId: 't1', content: 'file.txt', isError: false }))
    expect(done).toEqual({ id: 't1', result: { text: 'file.txt', isError: false } })
    expect(buffer.attach('t1', done?.result as NonNullable<typeof done>['result'])).toBe(true)
    expect(buffer.attach('gone', { text: '', isError: false })).toBe(false)
    expect(buffer.snapshot().map((l) => l.tool?.result?.text)).toEqual(['file.txt', undefined])
    expect(resultOfEvent(recorded({ kind: 'tool_result', toolUseId: 't', content: [{ type: 'text', text: 'a' }, { type: 'text', text: 'b' }], isError: true }))?.result).toEqual({ text: 'a\nb', isError: true })
    expect(resultOfEvent(recorded({ kind: 'text', text: 'x' }))).toBeNull()
  })

  it('glues consecutive text chunks into one line, a tool splits bubbles', () => {
    const buffer = new StreamBuffer()
    const text = (t: string) => linesOfEvent(recorded({ kind: 'text', text: t }))
    const tool = linesOfEvent(recorded({ kind: 'tool_use', toolUseId: 't', name: 'Read', input: {} }))
    buffer.push([...text('Agent, C'), ...text('LI de N'), ...text('ous'), ...tool, ...text('a'), ...text('b')])
    expect(buffer.snapshot().map((l) => [l.kind, l.text])).toEqual([['text', 'Agent, CLI de Nous'], ['tool', 'Read'], ['text', 'ab']])
  })

  it('reads the model from the init event only', () => {
    expect(modelOfEvent(recorded({ kind: 'system', subtype: 'init', model: 'claude-sonnet-5-5' }))).toBe('claude-sonnet-5-5')
    expect(modelOfEvent(recorded({ kind: 'system', subtype: 'init', model: null }))).toBeNull()
    expect(modelOfEvent(recorded({ kind: 'system', subtype: 'hook_started', model: 'x' }))).toBeNull()
  })

  it('formats the context fill, and shows the tokens alone without a window', () => {
    expect(formatCount(950)).toBe('950')
    expect(formatCount(62842)).toBe('62,8 k')
    expect(formatCount(200000)).toBe('200 k')
    expect(contextLabel({ tokens: 62842, window: 200000, percent: 31.4 })).toEqual({ text: '62,8 k / 200 k (31 %)', percent: 31 })
    expect(contextLabel({ tokens: 62842, window: 0, percent: 0 })).toEqual({ text: '62,8 k tokens', percent: null })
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

/** A phone-width viewport: the page renders the plain list. */
function simulatePhone() {
  vi.stubGlobal(
    'matchMedia',
    vi.fn((query: string) => ({ matches: true, media: query, addEventListener: () => {}, removeEventListener: () => {} })),
  )
}

describe('SessionsPage on a phone', () => {
  beforeEach(simulatePhone)
  afterEach(() => vi.unstubAllGlobals())

  it('lists active sessions first, filters by status and project, links only those with a url, with no stop button', async () => {
    mockApi({
      'GET /remote-sessions': {
        body: [
          remote({ id: 'r1', name: 'Alpha', startedAt: '2026-11-06T10:00:00Z' }),
          { ...remote({ id: 'r2', name: 'Beta', projectId: 'p2', projectName: 'Autre', status: 'failed', error: 'boom' }), url: undefined },
          remote({ id: 'r3', name: 'Gamma', startedAt: '2026-11-06T11:00:00Z' }),
        ],
      },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByText('Alpha')).toBeInTheDocument()
    expect(screen.getAllByRole('listitem').map((li) => li.textContent)).toEqual([expect.stringContaining('Gamma'), expect.stringContaining('Alpha')])
    expect(screen.getAllByRole('link', { name: 'Ouvrir' })[0]).toHaveAttribute('href', 'https://claude.ai/code/x')
    expect(screen.getByRole('button', { name: 'Actives (2)' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.queryByRole('button', { name: 'Arrêter' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Terminées (1)' }))
    expect(screen.getByText('boom')).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Ouvrir' })).toBeNull()
    fireEvent.change(screen.getByLabelText('Projet'), { target: { value: 'p1' } })
    expect(screen.getByText('Aucune session terminée.')).toBeInTheDocument()
  })

  it('shows studio conversations by status (one unified list), project named from the projects list', async () => {
    const question = session({ id: 'c2', title: 'Question', status: 'running', projectId: 'p1', origin: { kind: 'studio-chat' }, pendingQuestion: { toolUseId: 't', questions: [] } })
    mockApi({
      'GET /remote-sessions': { body: [] },
      'GET /projects': { body: [project] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': {
        body: [
          session({ id: 'c1', title: 'Finie', status: 'done', projectId: 'p1', origin: { kind: 'studio-chat' } }),
          question,
          session({ id: 'c3', title: 'Ancienne', status: 'waiting_user', projectId: 'p1', origin: { kind: 'studio-chat' } }),
        ].map((chat) => ({ id: chat.id, origin: 'studio-chat', session: chat })),
      },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByRole('link', { name: /Question/ })).toHaveTextContent('Pixelhood')
    expect(screen.queryByText('Finie')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'À répondre (2)' }))
    expect(screen.getByText('Question')).toBeInTheDocument()
    expect(screen.getByText('Ancienne')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Terminées (1)' }))
    expect(screen.getByText('Finie')).toBeInTheDocument()
  })

  it('shows the empty state', async () => {
    mockApi({ 'GET /remote-sessions': { body: [] } })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByText('Aucune session en cours.')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'À répondre (0)' }))
    expect(screen.getByText('Rien à répondre.')).toBeInTheDocument()
  })

  it('keeps the desktop workspace, the 100-list and the terminals out of the phone list', async () => {
    mockApi({
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=external': { body: [{ id: 'c1', provider: 'claude', cwd: 'C:/p/Pixelhood', firstPrompt: 'Corriger le saut', modified: '2026-11-06T10:00:00Z' }] },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByText('Aucune session en cours.')).toBeInTheDocument()
    expect(screen.queryByText('Corriger le saut')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Reprendre' })).toBeNull()
    expect(screen.getByRole('link', { name: 'Nouvelle conversation' })).toHaveAttribute('title', 'Nouvelle conversation')
    expect(screen.queryByRole('button', { name: 'Nouvelle session' })).toBeNull()
  })

  it('renames daemon sessions via the pencil button and omits it on remote sessions', async () => {
    const calls = mockApi({
      'GET /remote-sessions': { body: [remote({ id: 'r1', name: 'Distante' })] },
      'GET /projects': { body: [project] },
      'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': { body: [{ id: 'c1', origin: 'studio-chat', session: session({ id: 'c1', title: 'Locale', projectId: 'p1', origin: { kind: 'studio-chat' } }) }] },
      'PATCH /sessions/c1': { body: { id: 'c1', title: 'Nouveau' } },
    })
    renderPage(SessionsPage, { pattern: '/sessions', url: '/sessions' })
    expect(await screen.findByText('Distante')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Renommer Distante' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Renommer Locale' }))
    const input = screen.getByLabelText('Renommer la session')
    fireEvent.change(input, { target: { value: '  Nouveau  ' } })
    fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(calls.find((call) => call.method === 'PATCH' && call.path === '/sessions/c1')?.body).toEqual({ title: 'Nouveau' }))
  })
})

describe('buildSessionList', () => {
  it('puts an older chat still in use before a newer one left alone', () => {
    const items = buildSessionList(
      [
        session({ id: 'newer', status: 'done', startedAt: '2026-11-06T09:00:00Z', endedAt: '2026-11-06T09:30:00Z' }),
        session({ id: 'in-use', status: 'done', startedAt: '2026-11-04T09:00:00Z', endedAt: '2026-11-07T00:00:00Z', lastActivityAt: '2026-11-06T18:00:00Z' }),
      ],
      [],
      new Map(),
    )
    expect(items.map((item) => item.id)).toEqual(['in-use', 'newer'])
    expect(items[0]?.at).toBe(Date.parse('2026-11-06T18:00:00Z'))
  })

  it('buckets by status and orders input, active, done, newest first', () => {
    const names = new Map([['p1', 'Pixelhood']])
    const items = buildSessionList(
      [
        session({ id: 'old', status: 'running', startedAt: '2026-11-06T09:00:00Z', projectId: 'p1' }),
        session({ id: 'new', status: 'queued', startedAt: '2026-11-06T12:00:00Z' }),
        session({ id: 'ask', status: 'waiting_user', startedAt: '2026-11-06T08:00:00Z' }),
        session({ id: 'pend', status: 'running', startedAt: '2026-11-06T07:00:00Z', pendingQuestion: { toolUseId: 't', questions: [] } }),
        session({ id: 'end', status: 'orphaned', startedAt: '2026-11-06T13:00:00Z' }),
      ],
      [remote({ id: 'rx', status: 'exited', startedAt: '2026-11-06T14:00:00Z' }), remote({ id: 'rs', status: 'starting', startedAt: '2026-11-06T11:00:00Z' })],
      names,
    )
    expect(items.map((item) => `${item.id}:${item.bucket}`)).toEqual(['ask:input', 'pend:input', 'new:active', 'rs:active', 'old:active', 'rx:done', 'end:done'])
    expect(items.find((item) => item.id === 'old')?.projectName).toBe('Pixelhood')
  })
})


describe('past provider sessions in unified Sidebar', () => {
  const past = [
    { id: 'c1', provider: 'claude', cwd: 'C:/p/Pixelhood', firstPrompt: 'Corriger le saut', modified: '2026-11-06T10:00:00Z' },
    { id: 'g1', provider: 'gemini', cwd: 'C:/p/Pixelhood', firstPrompt: 'Ajouter une carte', modified: '2026-11-05T10:00:00Z', gitBranch: 'feat/carte' },
  ]
  beforeEach(() => {
    localStorage.setItem('aidp-studio.uiPrefs', JSON.stringify({ externalSources: ['claude', 'gemini'] }))
    resetUiPrefs()
  })
  const term = { id: 't9', title: 'x', cwd: 'C:/p/Pixelhood', kind: 'claude', provider: 'claude', providerSessionId: 'c1', alive: true, cols: 80, rows: 24, startedAt: '' }

  it('lists them under Plus ancien with gitBranch and resumes one through POST /terminals', async () => {
    const calls = mockApi({
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=external': { body: past },
      'GET /terminals': { body: { items: [] } },
      'POST /terminals': { body: { ...term, id: 't2', providerSessionId: 'g1' } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    fireEvent.click(await screen.findByRole('button', { name: /Plus ancien/ }))
    expect(screen.getByText('feat/carte')).toBeInTheDocument()
    expect(screen.queryByText('gemini')).toBeNull()
    fireEvent.change(screen.getByLabelText('Filtrer les sessions'), { target: { value: 'carte' } })
    expect(screen.queryByText('Corriger le saut')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: /Ajouter une carte/ }))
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

  it('asks for none and lists none by default', async () => {
    localStorage.clear()
    resetUiPrefs()
    const calls = mockApi({ 'GET /remote-sessions': { body: [] }, 'GET /sessions/unified?origin=external': { body: past }, 'GET /terminals': { body: { items: [] } } })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    await waitFor(() => expect(calls.some((call) => call.path === '/terminals')).toBe(true))
    expect(calls.some((call) => call.path.includes('origin=external'))).toBe(false)
    expect(screen.queryByRole('button', { name: /Plus ancien/ })).toBeNull()
  })

  it('reuses a live terminal of that session instead of starting another', async () => {
    const calls = mockApi({
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=external': { body: past },
      'GET /terminals': { body: { items: [term] } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    fireEvent.click(await screen.findByRole('button', { name: /Plus ancien/ }))
    fireEvent.click(screen.getByRole('button', { name: /Corriger le saut/ }))
    expect(calls.some((call) => call.method === 'POST')).toBe(false)
  })

  it('caps at 100 newest while filter covers all', async () => {
    const many = Array.from({ length: 120 }, (_, i) => ({
      id: `m${i}`,
      provider: 'claude',
      cwd: 'C:/p/Pixelhood',
      firstPrompt: `Tâche ${i}`,
      modified: new Date(Date.UTC(2026, 0, 1, 0, i)).toISOString(),
    }))
    mockApi({ 'GET /remote-sessions': { body: [] }, 'GET /sessions/unified?origin=external': { body: many }, 'GET /terminals': { body: { items: [] } } })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    fireEvent.click(await screen.findByRole('button', { name: /Plus ancien/ }))
    expect(screen.queryByText('Tâche 0')).toBeNull()
    fireEvent.change(screen.getByLabelText('Filtrer les sessions'), { target: { value: 'Tâche 0' } })
    expect(screen.getByText('Tâche 0')).toBeInTheDocument()
  })

  it('shows the error when the resume fails', async () => {
    mockApi({
      'GET /remote-sessions': { body: [] },
      'GET /sessions/unified?origin=external': { body: past },
      'GET /terminals': { body: { items: [] } },
      'POST /terminals': { status: 500, body: { error: 'no provider' } },
    })
    renderPage(() => <Sidebar onSearch={() => {}} />, { pattern: '/sessions', url: '/sessions' })
    fireEvent.click(await screen.findByRole('button', { name: /Plus ancien/ }))
    fireEvent.click(screen.getByRole('button', { name: /Corriger le saut/ }))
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
    expect(screen.getByRole('button', { name: 'Arrêter' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Arrêter' }))
    expect(screen.queryByRole('button', { name: 'Interrompre' })).toBeNull()
    fireEvent.change(screen.getByLabelText('Message à Claude'), { target: { value: ' Et ensuite ? ' } })
    expect(screen.getByRole('button', { name: 'Envoyer' })).toHaveAttribute('title', 'Envoyer')
    fireEvent.click(screen.getByRole('button', { name: 'Envoyer' }))
    await waitFor(() => expect(calls.filter((call) => call.method === 'POST')).toHaveLength(2))
    expect(calls.find((call) => call.path === '/sessions/s1/reply')?.body).toEqual({ text: 'Et ensuite ?' })
    expect(calls.some((call) => call.path === '/sessions/s1/interrupt')).toBe(true)
    emit(recorded({ kind: 'turn_end', result: 'Bonjour !', isError: false }))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Interrompre' })).toBeNull())
  })

  it('shows the main agent line and expands a tool call to its input and result', async () => {
    open(session({ provider: 'claude', effort: 'high', context: { tokens: 62842, window: 200000, percent: 31.4 } }))
    await waitFor(() => expect(streamHeaders).not.toBeNull())
    emit(recorded({ kind: 'system', subtype: 'init', model: 'claude-sonnet-5-5' }))
    emit(recorded({ kind: 'tool_use', toolUseId: 't1', name: 'Bash', input: { command: 'ls -la' } }))
    emit(recorded({ kind: 'tool_use', toolUseId: 't2', name: 'Skill', input: { skill: 'unity-csharp-dev' } }))
    emit(recorded({ kind: 'tool_result', toolUseId: 't1', content: 'total 0', isError: false }))
    expect(await screen.findByText('claude · claude-sonnet-5-5 · high')).toBeInTheDocument()
    expect(screen.getByRole('progressbar', { name: 'Contexte utilisé' })).toHaveAttribute('aria-valuenow', '31')
    fireEvent.click(await screen.findByRole('button', { name: /2 appels outils/ }))
    expect(screen.getByText('Skill')).toBeInTheDocument()
    expect(screen.queryByText('total 0')).toBeNull()
    fireEvent.click(await screen.findByRole('button', { name: /Bash.*ls -la/ }))
    expect(await screen.findByText('total 0')).toBeInTheDocument()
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

  describe('on a phone', () => {
    const phone = () => vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('max-width: 767'), media: query, addEventListener: () => {}, removeEventListener: () => {} }))

    it('keeps Terminer in the ⋮ menu, with its confirmation, and no Interrompre in the header', async () => {
      phone()
      const calls = open(session({}))
      await screen.findByLabelText('Message à Claude')
      expect(screen.queryByRole('button', { name: 'Terminer' })).toBeNull()
      expect(screen.queryByRole('button', { name: 'Interrompre' })).toBeNull()
      expect(screen.getByRole('button', { name: 'Quotas : aucun relevé' })).toBeInTheDocument()
      fireEvent.click(screen.getByRole('button', { name: 'Plus d’actions' }))
      expect(screen.getByRole('menuitem', { name: 'Panneau de session' })).toBeInTheDocument()
      fireEvent.click(screen.getByRole('button', { name: 'Terminer' }))
      fireEvent.click(screen.getByRole('button', { name: 'Oui, confirmer' }))
      await waitFor(() => expect(calls.some((call) => call.path === '/sessions/s1/cancel')).toBe(true))
    })

    it('stops the turn from the composer', async () => {
      phone()
      const calls = open(session({}))
      fireEvent.click(await screen.findByRole('button', { name: 'Arrêter' }))
      await waitFor(() => expect(calls.some((call) => call.path === '/sessions/s1/interrupt')).toBe(true))
    })

    it('opens a pending clarify in a mobile bottom sheet that lowers to a docked bar', async () => {
      phone()
      const pendingQuestion = {
        toolUseId: 'c1',
        questions: [{ question: 'Quel rendu ?', options: [{ label: 'Halo 2D (Recommended)' }, { label: 'URP 2D' }] }],
      }
      open(session({ pendingQuestion }))
      const sheet = await screen.findByRole('dialog', { name: 'Question de l’agent' })
      fireEvent.click(sheet.querySelector('button[aria-label="Rabaisser la question"]') as HTMLElement)
      expect(screen.queryByRole('dialog')).toBeNull()
      expect(screen.getByRole('button', { name: /Question en attente/ })).toBeInTheDocument()
    })
  })

  it('answers a tool permission prompt', async () => {
    const pendingQuestion = {
      toolUseId: 'r1',
      questions: [{ question: 'Allow this Claude action?', options: [{ label: 'Deny', description: 'Bash' }, { label: 'Allow', description: 'Bash\n{"command":"ls"}' }] }],
    }
    const calls = open(session({ pendingQuestion }))
    fireEvent.click(await screen.findByRole('button', { name: 'Autoriser' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions/s1/reply')).toBe(true))
    expect(calls.find((call) => call.path === '/sessions/s1/reply')?.body).toEqual({ answers: { 'Allow this Claude action?': { answer: 'Allow' } }, toolUseId: 'r1' })
  })

  it('locks the reply box once the session is over', async () => {
    open(session({ status: 'done' }))
    expect(await screen.findByLabelText('Message à Claude')).toBeDisabled()
    expect(screen.queryByRole('button', { name: 'Interrompre' })).toBeNull()
  })

  it.each([
    ['waiting_user', false, 'Ajouter une consigne : elle sera mise en file d’attente'],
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
    for (const status of ['starting', 'running', 'waiting_user', 'cancelling', 'idle']) expect([status, isLive(status), isFinal(status)]).toEqual([status, true, false])
    for (const status of ['done', 'failed', 'cancelled', 'orphaned']) expect([status, isLive(status), isFinal(status)]).toEqual([status, false, true])
    expect([isLive('queued'), isFinal('queued'), isLive(undefined)]).toEqual([false, false, false])
  })

  it('labels the new statuses', () => {
    render(<>{['starting', 'waiting_user', 'cancelling', 'idle'].map((status) => <SessionStatusPill key={status} status={status} />)}</>)
    for (const label of ['Démarrage', 'En attente de réponse', 'Annulation…', 'Inactif']) expect(screen.getByText(label)).toBeInTheDocument()
  })

  it('keeps an idle session in the active bucket, apart from « À répondre »', () => {
    const chat = (id: string, status: string): SessionInfo => ({ id, status, startedAt: '2026-11-06T10:00:00Z' })
    const items = buildSessionList([chat('a', 'idle'), chat('b', 'waiting_user')], [], new Map())
    expect(Object.fromEntries(items.map((item) => [item.id, item.bucket]))).toEqual({ a: 'active', b: 'input' })
  })

  it('reads the new statuses in liveness', () => {
    const live = (status: string) => livenessOf({ status, awaitingReply: false, lastEventAt: null, now: 0 })
    expect([live('starting'), live('waiting_user'), live('cancelling'), live('orphaned'), live('mystery')]).toEqual(['queued', 'awaiting', 'unknown', 'failed', 'unknown'])
  })
})
