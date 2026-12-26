import { stepState } from '../../test/steps'
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import type { FlowRun } from '../../api/types'
import { mockApi, renderPage, testQueryClient } from '../../test/harness'
import { f1Keys } from '../../api/f1queries'
import IssuePage from './IssuePage'
import { Markdown, parseMarkdown } from './markdown'
import { linesOfEvent, SseParser, STREAM_CAPACITY, StreamBuffer } from './stream'
import { agoLabel, livenessOf, SILENT_MAX_MS, WORKING_MAX_MS } from './liveness'
import { summariseTool } from './stream'
import { buildTimeline, runIdsOf, sessionOfStep } from './flowTimeline'

const flow: FlowRun = {
  key: 'GH-12',
  def: {
    id: 'dev-unity',
    version: 1,
    steps: [
      { id: 'plan', phase: 'plan' },
      { id: 'implement', phase: 'realisation' },
      { id: 'merge_gate', phase: 'merge', kind: 'human' },
    ],
  },
  status: 'waiting_human',
  current: 'merge_gate',
  steps: {
    plan: stepState({ status: 'done', started_at: '2026-11-06T10:00:00Z', finished_at: '2026-11-06T10:05:00Z', outputs: { tokens: 1200 } }),
    implement: stepState({ status: 'done', iteration: 2, started_at: '2026-11-06T10:05:00Z', finished_at: '2026-11-06T11:10:00Z' }),
    merge_gate: stepState({ status: 'waiting_human' }),
  },
  sessions: { 'plan:1:start_pipeline': 'run-a', 'implement:1:start_pipeline': 'run-b' },
}

const ROUTES = {
  'GET /tickets/GH-12': { body: { ticket: { key: 'GH-12', summary: 'Dash en l’air', status: 'in-review', githubNumber: 12, route: 'code' }, body: '' } },
  'GET /flows/GH-12': { body: flow },
}
const render12 = (tab = 'deroule') => renderPage(IssuePage, { pattern: '/issue/$key', url: `/issue/GH-12?tab=${tab}` })

describe('timeline', () => {
  it('groups the steps by phase with duration, tokens and iteration', () => {
    const phases = buildTimeline(flow)
    expect(phases.map((phase) => phase.phase)).toEqual(['plan', 'realisation', 'merge'])
    expect(phases[0]?.steps[0]?.tokens).toBe(1200)
    expect(phases[1]?.steps[0]?.iteration).toBe(2)
    expect(phases[2]?.steps[0]?.status).toBe('waiting_human')
  })

  it('finds the run of a step and the distinct runs of the flow', () => {
    expect(sessionOfStep(flow, 'implement')).toBe('run-b')
    expect(sessionOfStep(flow, 'merge_gate')).toBeNull()
    expect(runIdsOf(flow)).toEqual(['run-a', 'run-b'])
  })
})

describe('session stream buffer', () => {
  it('keeps only the last lines, whatever the volume', () => {
    const buffer = new StreamBuffer()
    for (let index = 0; index < STREAM_CAPACITY * 3; index += 1) buffer.push([{ kind: index % 2 ? 'text' : 'done', text: `l${index}` }])
    const lines = buffer.snapshot()
    expect(lines).toHaveLength(STREAM_CAPACITY)
    expect(lines[0]?.text).toBe(`l${STREAM_CAPACITY * 2}`)
    expect(lines.at(-1)?.text).toBe(`l${STREAM_CAPACITY * 3 - 1}`)
    expect(buffer.total).toBe(STREAM_CAPACITY * 3)
  })

  it('reads text, tool, question and done events', () => {
    const assistant = {
      type: 'assistant',
      message: { content: [{ type: 'text', text: 'Je lis le plan' }, { type: 'tool_use', name: 'Read' }, { type: 'tool_use', name: 'AskUserQuestion' }] },
    }
    expect(linesOfEvent(assistant).map((line) => line.kind)).toEqual(['text', 'tool', 'question'])
    expect(linesOfEvent({ type: 'done', status: 'done' })[0]?.kind).toBe('done')
    expect(linesOfEvent('nope')).toEqual([])
  })
})

describe('SseParser', () => {
  it('rebuilds events cut anywhere, several per chunk, and ignores comments', () => {
    const parser = new SseParser()
    expect(parser.push(': connected\n\ndata: {"a"')).toEqual([])
    expect(parser.push(':1}\n\ndata: {"b":2}\n\n: ping\n\ndata: {"ty')).toEqual(['{"a":1}', '{"b":2}'])
    expect(parser.push('pe":"done"}\r\n\r\n')).toEqual(['{"type":"done"}'])
    expect(linesOfEvent(JSON.parse('{"type":"done","status":"done"}'))[0]?.kind).toBe('done')
  })
})

describe('markdown', () => {
  it('parses headings, lists and code, and never injects HTML', () => {
    const blocks = parseMarkdown('# Titre\n\n- a\n- b\n\n```\ncode\n```\n')
    expect(blocks.map((block) => block.type)).toEqual(['heading', 'list', 'code'])
    const { container } = render(<Markdown source={'<img src=x onerror=alert(1)> **gras** [lien](https://example.com)'} />)
    expect(container.querySelector('img')).toBeNull()
    expect(container.querySelector('strong')).toHaveTextContent('gras')
    expect(container.querySelector('a')).toHaveAttribute('href', 'https://example.com')
  })
})

describe('IssuePage', () => {
  it('shows the header, the timeline by phase and the cost', async () => {
    mockApi({ ...ROUTES, 'GET /tickets/GH-12/cost': { body: { costUsd: 2.5, totals: { totalTokens: 0 } } }, 'GET /tickets/GH-12/pr': { body: { number: 40, state: 'open', additions: 10, deletions: 2 } } })
    render12()
    expect(await screen.findByRole('heading', { level: 1 })).toHaveTextContent('Dash en l’air')
    expect(await screen.findByText(/PR #40/)).toBeInTheDocument()
    expect(await screen.findByText(/2,50/)).toBeInTheDocument()
    // The job holding the current step is open first; the others open from the job list.
    expect(screen.getByRole('region', { name: 'Phase merge' })).toBeInTheDocument()
    fireEvent.click(within(screen.getByRole('complementary')).getByRole('button', { name: /realisation/ }))
    const phase = screen.getByRole('region', { name: 'Phase realisation' })
    expect(within(phase).getByText('implement')).toBeInTheDocument()
    expect(within(phase).getByText('itération 2')).toBeInTheDocument()
  })

  it('shows the pipeline of a step with its phases', async () => {
    mockApi({
      ...ROUTES,
      'GET /runs/run-b': {
        body: {
          runId: 'run-b',
          templateId: 'dev-unity',
          status: 'failed',
          startedAt: '2026-11-06T10:05:00Z',
          endedAt: '2026-11-06T11:10:00Z',
          stages: [
            { name: 'plan', status: 'done', attempts: 1, costUsd: 0.5, startedAt: '2026-11-06T10:05:00Z', finishedAt: '2026-11-06T10:20:00Z' },
            { name: 'implement', status: 'failed', attempts: 2, reason: 'compilation Unity en échec', costUsd: 1.25 },
            { name: 'playtest', status: 'pending' },
          ],
        },
      },
    })
    render12()
    fireEvent.click(within(await screen.findByRole('complementary')).getByRole('button', { name: /realisation/ }))
    const phase = screen.getByRole('region', { name: 'Phase realisation' })
    expect(await within(phase).findByText('dev-unity · 1/3')).toBeInTheDocument()
    fireEvent.click(within(phase).getByRole('button', { name: /implement/ }))
    const pipeline = await within(phase).findByRole('region', { name: 'Pipeline dev-unity' })
    expect(within(pipeline).getByText('1/3 phases')).toBeInTheDocument()
    expect(within(pipeline).getByText('playtest')).toBeInTheDocument()
    expect(within(pipeline).getByText('2 tentatives')).toBeInTheDocument()
    // The failed phase is open at once, with its reason.
    expect(within(pipeline).getByText('compilation Unity en échec')).toBeInTheDocument()
    expect(within(pipeline).getByText(/1,75/)).toBeInTheDocument()
  })

  it('approves the gate at once and asks before rejecting', async () => {
    const calls = mockApi({
      ...ROUTES,
      'POST /flows/GH-12/steps/merge_gate/approve': { body: { ok: true } },
      'POST /flows/GH-12/steps/merge_gate/reject': { body: { ok: true } },
    })
    render12()
    fireEvent.click(await screen.findByRole('button', { name: 'Approuver' }))
    await waitFor(() => expect(calls.some((c) => c.path === '/flows/GH-12/steps/merge_gate/approve')).toBe(true))
    fireEvent.click(screen.getByRole('button', { name: 'Rejeter' }))
    expect(calls.some((c) => c.path.endsWith('/reject'))).toBe(false)
    fireEvent.click(screen.getByRole('button', { name: 'Oui, confirmer' }))
    await waitFor(() => expect(calls.some((c) => c.path === '/flows/GH-12/steps/merge_gate/reject')).toBe(true))
  })

  it('lists proofs lazily from the run files route', async () => {
    mockApi({
      ...ROUTES,
      'GET /runs/run-a/files': { body: [{ path: 'shots/dash 1.png', size: 2048, kind: 'png', stage: 'test' }, { path: 'plan.md', size: 10, kind: 'md' }] },
      'GET /runs/run-b/files': { body: [{ path: 'demo.gif', size: 4096, kind: 'gif' }] },
    })
    render12()
    fireEvent.click(await screen.findByRole('tab', { name: 'Preuves' }))
    const images = await screen.findAllByRole('img')
    expect(images).toHaveLength(2)
    for (const image of images) expect(image).toHaveAttribute('loading', 'lazy')
    expect(images[0]).toHaveAttribute('src', '/api/runs/run-a/files/shots/dash%201.png')
  })

  it('says "bientôt disponible" when the files route is missing', async () => {
    mockApi(ROUTES)
    render12()
    fireEvent.click(await screen.findByRole('tab', { name: 'Preuves' }))
    expect(await screen.findByTestId('soon')).toHaveTextContent('bientôt disponible')
  })

  it('renders a Markdown artefact on demand', async () => {
    mockApi({
      ...ROUTES,
      'GET /runs/run-a/files': { body: [{ path: 'plan.md', size: 30, kind: 'md', stage: 'plan' }] },
      'GET /runs/run-b/files': { body: [] },
      'GET /runs/run-a/files/plan.md': { text: '# Plan\n\n- étape **un**' },
    })
    render12('artefacts')
    fireEvent.click(await screen.findByRole('button', { name: /plan\.md/ }))
    expect(await screen.findByText('étape')).toBeInTheDocument()
    expect(screen.getByText('un').tagName).toBe('STRONG')
  })

  it('shows the doctor section with cause, action and result', async () => {
    mockApi({
      ...ROUTES,
      'GET /flows/GH-12/doctor': {
        body: {
          key: 'GH-12',
          enabled: true,
          incidents: [
            {
              id: 'GH-12/implement@0',
              key: 'GH-12',
              ticket: 'GH-12',
              trigger: 'flow_failed',
              step: 'implement',
              detail: 'implement failed',
              status: 'fixed',
              detectedAt: '2026-11-09T10:00:00Z',
              updatedAt: '2026-11-09T10:05:00Z',
              diagnosis: { category: 'false_failure', cause: 'faux échec du report', confidence: 0.85, action: 'retry_step', needs_human: false, summary: '' },
              outcome: { action: 'retry_step', idempotencyKey: 'GH-12/implement@0:action', ok: true, detail: 'retried `implement`', at: '2026-11-09T10:05:00Z' },
              note: 'retry_step : retried `implement`',
              commented: true,
            },
          ],
        },
      },
    })
    render12()
    const section = await screen.findByRole('region', { name: 'Docteur' })
    expect(within(section).getByText('corrigé')).toBeInTheDocument()
    expect(within(section).getByText('faux échec du report')).toBeInTheDocument()
    expect(within(section).getByText(/confiance 85 %/)).toBeInTheDocument()
  })

  it('hides the doctor section when the daemon has no incident or no route', async () => {
    mockApi(ROUTES)
    render12()
    expect(await screen.findByRole('heading', { level: 1 })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Docteur' })).toBeNull()
  })
})

describe('ticket tabs', () => {
  const tabNames = () => screen.getAllByRole('tab').map((tab) => tab.textContent)

  it('lists the tabs, opens Résumé by default and keeps the gate above them', async () => {
    mockApi(ROUTES)
    render12('')
    expect(await screen.findByRole('group', { name: 'Validation requise' })).toBeInTheDocument()
    expect(tabNames().map((name) => name?.replace(/\(.*\)/, ''))).toEqual(['Résumé', 'Déroulé', 'Activité', 'Artefacts', 'Preuves', 'Hypothèses', 'Journal', 'Coûts'])
    expect(screen.getByRole('tab', { name: 'Résumé' })).toHaveAttribute('aria-selected', 'true')
    expect(screen.getByRole('combobox', { name: 'Forcer #12 vers' })).toBeInTheDocument()
    expect(screen.getByRole('tab', { name: /Déroulé/ })).toHaveAccessibleName(/Étape bloquée ou en attente de décision/)
  })

  it('moves with the arrow keys and writes the tab in the URL', async () => {
    mockApi(ROUTES)
    render12('')
    const first = await screen.findByRole('tab', { name: 'Résumé' })
    first.focus()
    fireEvent.keyDown(first, { key: 'ArrowRight' })
    await waitFor(() => expect(screen.getByRole('tab', { name: /Déroulé/ })).toHaveAttribute('aria-selected', 'true'))
    expect(await screen.findByRole('region', { name: 'Phase merge' })).toBeInTheDocument()
  })

  it('opens Activité by default while a session runs and shows its liveness', async () => {
    mockApi({
      ...ROUTES,
      'GET /flows/GH-12': { body: { ...flow, status: 'running', current: 'implement', steps: { ...flow.steps, implement: { status: 'running' }, merge_gate: { status: 'pending' } } } },
      'GET /sessions/run-b': { body: { id: 'run-b', status: 'running', model: 'high', startedAt: new Date().toISOString(), pendingQuestion: null } },
      'GET /sessions/run-a': { body: { id: 'run-a', status: 'done', startedAt: '2026-11-06T10:00:00Z', endedAt: '2026-11-06T10:05:00Z' } },
    })
    render12('')
    await waitFor(() => expect(screen.getByRole('tab', { name: /Activité/ })).toHaveAttribute('aria-selected', 'true'))
    expect(await screen.findByRole('region', { name: 'Session implement' })).toBeInTheDocument()
    expect(await screen.findByText('modèle high')).toBeInTheDocument()
    expect((await screen.findAllByText('travaille')).length).toBeGreaterThan(0)
    expect(await screen.findByText('terminé')).toBeInTheDocument()
  })

  it('resolves a native run id to its session instead of GET /sessions/<runId>', async () => {
    const calls = mockApi({
      ...ROUTES,
      'GET /flows/GH-12': { body: { ...flow, sessions: { 'implement:0:start_pipeline': '20261214-152049-494c' } } },
      'GET /runs/20261214-152049-494c': { body: { runId: '20261214-152049-494c', stages: [{ name: 'executor', status: 'done', sessionIds: ['sess-1'] }] } },
      'GET /sessions/sess-1': { body: { id: 'sess-1', status: 'done', model: 'medium', startedAt: '2026-11-06T10:00:00Z' } },
    })
    render12('activite')
    expect(await screen.findByText('modèle medium')).toBeInTheDocument()
    expect(calls.some((call) => call.path === '/sessions/20261214-152049-494c')).toBe(false)
  })

  it('shows the pending question with its reply form', async () => {
    const calls = mockApi({
      ...ROUTES,
      'GET /flows/GH-12': { body: { ...flow, status: 'running', current: 'implement', steps: { ...flow.steps, implement: { status: 'running' } } } },
      'GET /sessions/run-b': {
        body: { id: 'run-b', status: 'running', startedAt: new Date().toISOString(), pendingQuestion: { toolUseId: 't', questions: [{ question: 'Quelle voie ?' }] } },
      },
      'POST /sessions/run-b/reply': { body: { ok: true } },
    })
    render12('activite')
    expect((await screen.findAllByText('attend une réponse')).length).toBeGreaterThan(0)
    fireEvent.change(await screen.findByLabelText('Réponse : Quelle voie ?'), { target: { value: 'la 2' } })
    fireEvent.click(screen.getByRole('button', { name: 'Répondre' }))
    await waitFor(() => expect(calls.find((call) => call.path === '/sessions/run-b/reply')?.body).toEqual({ answers: { 'Quelle voie ?': { answer: 'la 2' } }, toolUseId: 't' }))
  })

  it('renders immediately from the board ticket cache while the detail request is still in flight', async () => {
    const queryClient = testQueryClient()
    queryClient.setQueryData(f1Keys.tickets, [
      { key: 'GH-50', summary: 'Ouverture immédiate', status: 'todo', githubNumber: 50, route: 'code' },
    ])
    const calls: string[] = []
    vi.spyOn(globalThis, 'fetch').mockImplementation((input) => {
      const path = String(input).replace(/^\/api/, '')
      calls.push(path)
      if (path === '/tickets/GH-50') return new Promise<Response>(() => {})
      return Promise.resolve(new Response('{"error":"not found"}', { status: 404, headers: { 'content-type': 'application/json' } }))
    })
    renderPage(IssuePage, { pattern: '/issue/$key', url: '/issue/GH-50', queryClient })
    expect(await screen.findByRole('heading', { level: 1 })).toHaveTextContent('Ouverture immédiate')
    expect(calls.includes('/tickets/GH-50/pr')).toBe(false)
  })
})

describe('liveness', () => {
  const base = { awaitingReply: false, lastEventAt: 1_000_000, now: 1_000_000 }
  it('classifies by the age of the last event', () => {
    expect(livenessOf({ ...base, status: 'running', now: base.now + WORKING_MAX_MS - 1 })).toBe('working')
    expect(livenessOf({ ...base, status: 'running', now: base.now + WORKING_MAX_MS })).toBe('silent')
    expect(livenessOf({ ...base, status: 'running', now: base.now + SILENT_MAX_MS - 1 })).toBe('silent')
    expect(livenessOf({ ...base, status: 'running', now: base.now + SILENT_MAX_MS })).toBe('stuck')
  })
  it('handles waiting, ended and unknown sessions', () => {
    expect(livenessOf({ ...base, status: 'running', awaitingReply: true, now: base.now + SILENT_MAX_MS * 3 })).toBe('awaiting')
    expect(livenessOf({ ...base, status: 'done' })).toBe('done')
    expect(livenessOf({ ...base, status: 'failed' })).toBe('failed')
    expect(livenessOf({ ...base, status: 'orphaned' })).toBe('failed')
    expect(livenessOf({ ...base, status: undefined })).toBe('unknown')
    expect(livenessOf({ ...base, status: 'running', lastEventAt: null, startedAt: new Date(base.now - 10_000).toISOString() })).toBe('working')
  })
  it('words the age and summarises a tool call on one line', () => {
    expect(agoLabel(null, 5)).toBe('aucune')
    expect(agoLabel(0, 12_000)).toBe('il y a 12 s')
    expect(agoLabel(0, 3 * 60_000)).toBe('il y a 3 min')
    expect(summariseTool('Read', { file_path: 'src/a.ts' })).toBe('Read · src/a.ts')
    expect(summariseTool('Bash', { command: `x
${'y'.repeat(300)}` }).length).toBeLessThan(120)
    expect(summariseTool('TodoWrite', {})).toBe('TodoWrite')
  })
})
