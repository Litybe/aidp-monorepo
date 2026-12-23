import { stepState } from '../../test/steps'
import { fireEvent, screen, waitFor } from '@testing-library/react'
import { vi } from 'vitest'
import { setSendListener } from '../../api/http'
import { refreshAfterAction } from '../../api/targetedRefresh'
import type { FlowRun, Ticket } from '../../api/types'
import { mockApi, renderPage } from '../../test/harness'
import IssuePage from './IssuePage'

const flow: FlowRun = {
  key: 'GH-227',
  def: {
    id: 'game-test-code-lite-sonnet',
    version: 1,
    steps: [{ id: 'merge_approval', phase: 'Merge', kind: 'human', prompt: 'Merger la PR ?', choices: ['approve'] }],
  },
  status: 'waiting_human',
  current: 'merge_approval',
  steps: { merge_approval: stepState({ status: 'waiting_human' }) },
  repo: 'game',
  pr: { number: 42, repository: 'org/game' },
  inbox: [
    {
      id: 'i1',
      step: 'merge_approval',
      iteration: 0,
      prompt: 'Merger la PR ?',
      choices: ['approve'],
      created_at: '2026-12-22T00:00:00Z',
      context: { findings: ['fuite mémoire dans Update'] },
    },
  ],
}

const ticket: Ticket = {
  key: 'GH-227',
  summary: 'Corriger la collision',
  status: 'in-review',
  githubNumber: 227,
  route: 'code',
}

const baseRoutes = () => ({
  'GET /tickets/GH-227': { body: { ticket, body: "## Critères d'acceptation\n- [ ] **CA-1** — Hitbox alignée" } },
  'GET /flows/GH-227': { body: flow },
  'GET /tickets/GH-227/pr': { body: { number: 42, repo: 'org/game', state: 'open', head: { ref: 'feat/GH-227', sha: 'abc1234' } } },
  'GET /projects': { body: [{ id: 'p1', name: 'game', path: 'W:/repo', runsCount: 0 }] },
  'POST /flows/GH-227/steps/merge_approval/reject': { body: { ...flow, status: 'escalated' } },
  'POST /worktrees/create': { body: { path: 'W:/wt/GH-227', branch: 'feat/GH-227' } },
  'POST /sessions': { body: { id: 'sess-9', status: 'running' } },
})

const escalated: FlowRun = {
  ...flow,
  status: 'escalated',
  steps: {
    merge_review: stepState({
      status: 'done',
      outputs: {
        findings: [{ check: 'tests', title: 'Test absent', file: 'Assets/Menu.cs', line: 12, evidence: 'aucun test ne couvre le menu' }],
        reasons: ['couverture insuffisante'],
      },
    }),
    merge_approval: stepState({ status: 'escalated', reason: 'rejected', outputs: { report: 'menu cassé' } }),
  },
}

async function clickReject() {
  const button = await screen.findByRole('button', { name: 'Rejeter' })
  await waitFor(() => expect(button).toBeEnabled())
  fireEvent.click(button)
}

const posts = (calls: { method: string; path: string; body: unknown }[]) => calls.filter((call) => call.method === 'POST')

describe('RejectMergeModal', () => {
  it('requires a reason then rejects before opening a session on the PR branch', async () => {
    const calls = mockApi(baseRoutes())
    renderPage(IssuePage, { pattern: '/issue/$key', url: '/issue/GH-227?tab=resume' })

    await clickReject()
    const dialog = await screen.findByRole('dialog', { name: 'Rejeter le merge' })
    const submit = screen.getByRole('button', { name: 'Rejeter et corriger' })
    expect(submit).toBeDisabled()

    fireEvent.change(screen.getByLabelText('Ce qui ne va pas'), { target: { value: 'hitbox décalée' } })
    expect(submit).toBeEnabled()
    fireEvent.click(submit)

    await waitFor(() => {
      expect(posts(calls).map((call) => call.path)).toEqual([
        '/flows/GH-227/steps/merge_approval/reject',
        '/worktrees/create',
        '/sessions',
      ])
    })
    const sent = posts(calls)
    expect(sent[0]?.body).toEqual({ report: 'hitbox décalée' })
    expect(sent[1]?.body).toEqual({ path: 'W:/repo', branch: 'feat/GH-227', pr: { repo: 'org/game', number: 42 } })
    const sessionBody = sent[2]?.body as { origin: { kind: string }; workspace: { kind: string; path: string }; prompt: string }
    expect(sessionBody.origin).toEqual({ kind: 'studio-chat' })
    expect(sessionBody.workspace).toEqual({ kind: 'path', path: 'W:/wt/GH-227' })
    expect(sessionBody.prompt).toContain('GH-227')
    expect(sessionBody.prompt).toContain('org/game#42')
    expect(sessionBody.prompt).toContain('feat/GH-227')
    expect(sessionBody.prompt).toContain('hitbox décalée')
    expect(sessionBody.prompt).toContain('CA-1')
    expect(sessionBody.prompt).toContain('fuite mémoire dans Update')
    expect(dialog).not.toBeInTheDocument()
  })

  it('retries session creation alone without calling reject again', async () => {
    let sessionCalls = 0
    const calls = mockApi({
      ...baseRoutes(),
      'POST /sessions': () => {
        sessionCalls += 1
        return sessionCalls === 1
          ? { status: 500, body: { error: 'boom session' } }
          : { body: { id: 'sess-10', status: 'running' } }
      },
    })
    renderPage(IssuePage, { pattern: '/issue/$key', url: '/issue/GH-227?tab=resume' })

    await clickReject()
    fireEvent.change(await screen.findByLabelText('Ce qui ne va pas'), { target: { value: 'corriger le son' } })
    fireEvent.click(screen.getByRole('button', { name: 'Rejeter et corriger' }))

    expect(await screen.findByText(/boom session/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Réessayer la session' }))

    await waitFor(() => {
      expect(posts(calls).filter((call) => call.path === '/sessions')).toHaveLength(2)
    })
    expect(posts(calls).filter((call) => call.path.endsWith('/reject'))).toHaveLength(1)
  })

  it('stays open with the session error once the flow is escalated', async () => {
    let rejected = false
    const calls = mockApi({
      ...baseRoutes(),
      'GET /flows/GH-227': () => ({ body: rejected ? escalated : flow }),
      'POST /flows/GH-227/steps/merge_approval/reject': () => {
        rejected = true
        return { body: escalated }
      },
      'POST /sessions': { status: 500, body: { error: 'boom session' } },
    })
    const { queryClient } = renderPage(IssuePage, { pattern: '/issue/$key', url: '/issue/GH-227?tab=resume' })
    setSendListener((path) => refreshAfterAction(path, queryClient))

    await clickReject()
    fireEvent.change(await screen.findByLabelText('Ce qui ne va pas'), { target: { value: 'corriger le son' } })
    fireEvent.click(screen.getByRole('button', { name: 'Rejeter et corriger' }))

    // Behind the open dialog, so hidden from assistive technology.
    expect(await screen.findByRole('button', { name: 'Ouvrir une session de correction', hidden: true })).toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Validation requise' })).toBeNull()
    expect(await screen.findByText(/boom session/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Réessayer la session' })).toBeEnabled()
    expect(posts(calls).filter((call) => call.path.endsWith('/reject'))).toHaveLength(1)
    setSendListener(null)
  })

  it('reopens a fix session on a rejected flow without rejecting again', async () => {
    const calls = mockApi({ ...baseRoutes(), 'GET /flows/GH-227': { body: escalated } })
    renderPage(IssuePage, { pattern: '/issue/$key', url: '/issue/GH-227?tab=resume' })

    fireEvent.click(await screen.findByRole('button', { name: 'Ouvrir une session de correction' }))
    expect(screen.getByLabelText('Ce qui ne va pas')).toHaveValue('menu cassé')
    fireEvent.click(screen.getByRole('button', { name: 'Ouvrir la session' }))

    await waitFor(() => expect(posts(calls).map((call) => call.path)).toEqual(['/worktrees/create', '/sessions']))
    const prompt = (posts(calls)[1]?.body as { prompt: string }).prompt
    expect(prompt).toContain('menu cassé')
    expect(prompt).toContain('- [tests] Test absent (Assets/Menu.cs:12) — aucun test ne couvre le menu')
    expect(prompt).toContain('- couverture insuffisante')
  })

  it('tells that a queued session waits instead of opening it', async () => {
    mockApi({ ...baseRoutes(), 'POST /sessions': { body: { id: 'q1', status: 'queued' } } })
    renderPage(IssuePage, { pattern: '/issue/$key', url: '/issue/GH-227?tab=resume' })

    await clickReject()
    fireEvent.change(await screen.findByLabelText('Ce qui ne va pas'), { target: { value: 'son' } })
    fireEvent.click(screen.getByRole('button', { name: 'Rejeter et corriger' }))

    expect(await screen.findByText(/file d'attente/)).toBeInTheDocument()
  })

  it('disables Rejeter while the pull request loads', async () => {
    mockApi(baseRoutes())
    const spy = vi.mocked(globalThis.fetch)
    const answer = spy.getMockImplementation()
    spy.mockImplementation((input, init) =>
      String(input).endsWith('/tickets/GH-227/pr') || !answer ? new Promise<Response>(() => {}) : answer(input, init),
    )
    renderPage(IssuePage, { pattern: '/issue/$key', url: '/issue/GH-227?tab=resume' })

    expect(await screen.findByRole('button', { name: 'Rejeter' })).toBeDisabled()
  })
})
