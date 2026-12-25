import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { InboxEntry, Ticket } from '../../api/types'
import { mockApi, renderPage } from '../../test/harness'
import HomePage, { HOME_INBOX_MAX } from './HomePage'
import { pipelineSegments, summarize } from './summary'

const ready: Ticket = { key: 'GH-12', summary: 'Dash en l’air', status: 'todo', labels: ['aidp:ready'], githubNumber: 12 }
const running: Ticket = {
  key: 'GH-13',
  summary: 'Sprite du héros',
  status: 'in-progress',
  route: 'art',
  githubNumber: 13,
  flowSummary: { flowKey: 'GH-13', status: 'running', phase: 'implement', stepId: 'art-produce', iteration: 1, startedAt: new Date(Date.now() - 5 * 60_000).toISOString() },
}
const waiting: Ticket = {
  key: 'GH-14',
  summary: 'Salle du boss',
  status: 'in-progress',
  githubNumber: 14,
  flowSummary: { flowKey: 'GH-14', status: 'waiting_human', phase: 'review', stepId: 'review_gate', iteration: 2, startedAt: null },
}
const blocked: Ticket = { key: 'GH-15', summary: 'HUD cassé', status: 'blocked: ci-failed', githubNumber: 15 }
const merge: InboxEntry = { kind: 'flow.human', action: 'decide', title: 'Merger la PR de GH-14', detail: 'GH-14 / merge_gate', fingerprint: 'f1', at: '2026-11-06T10:00:00Z', urgency: 5 }

describe('summarize', () => {
  it('counts the active flows, the ones waiting for a human and the tickets per column', () => {
    const summary = summarize([ready, running, waiting, blocked])
    expect(summary.active.map((ticket) => ticket.key)).toEqual(['GH-13', 'GH-14'])
    expect(summary.waiting).toBe(1)
    expect(summary.counts.ready).toBe(1)
    expect(summary.counts.realisation).toBe(1)
    expect(summary.counts.blocked).toBe(1)
    expect(summary.total).toBe(4)
  })

  it('spreads the pipeline bar over the non-empty columns only', () => {
    const segments = pipelineSegments(summarize([ready, blocked]))
    expect(segments.map((segment) => segment.id)).toEqual(['ready', 'blocked'])
    expect(segments[0]?.percent).toBe(50)
    expect(pipelineSegments(summarize([]))).toEqual([])
  })
})

describe('HomePage', () => {
  it('shows active runs, tickets to validate with actions, and queued tickets', async () => {
    const calls = mockApi({
      'GET /tickets': { body: [ready, running, waiting, blocked] },
      'GET /inbox': { body: [merge] },
      'POST /flows/GH-14/steps/merge_gate/approve': { body: { ok: true } },
      'POST /flows/GH-13/pause': { body: { ok: true } },
    })
    renderPage(HomePage)

    const active = await screen.findByRole('region', { name: 'Runs en cours' })
    expect(await within(active).findByText('Sprite du héros')).toBeInTheDocument()
    expect(within(active).getByText('décision attendue')).toBeInTheDocument()
    expect(within(active).getByText('5 min')).toBeInTheDocument()
    fireEvent.click(within(active).getByRole('button', { name: 'Pause du flow' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/flows/GH-13/pause')).toBe(true))

    const decisions = screen.getByRole('region', { name: 'Tickets à valider' })
    fireEvent.click(within(decisions).getByRole('button', { name: 'Merger' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/flows/GH-14/steps/merge_gate/approve')).toBe(true))
    expect(within(decisions).getByText('HUD cassé')).toBeInTheDocument()

    const queue = screen.getByRole('region', { name: "File d'attente" })
    expect(within(queue).getByText('Dash en l’air')).toBeInTheDocument()
  })

  it('caps the decisions shown and links to the full inbox', async () => {
    const many = Array.from({ length: HOME_INBOX_MAX + 2 }, (_, index) => ({ ...merge, title: `Merge ${index}`, detail: `GH-${index} / merge_gate`, fingerprint: `f${index}` }))
    mockApi({ 'GET /tickets': { body: [] }, 'GET /inbox': { body: many } })
    renderPage(HomePage)
    expect(await screen.findByRole('link', { name: `Voir l'inbox (${HOME_INBOX_MAX + 2})` })).toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: 'Merger' })).toHaveLength(HOME_INBOX_MAX)
    expect(screen.getByText('Aucun flow actif.')).toBeInTheDocument()
  })

  it('refreshes quotas from the Quotas section header', async () => {
    const calls = mockApi({
      'GET /tickets': { body: [] },
      'GET /inbox': { body: [] },
      'POST /usage/provider-quotas/refresh': { body: { providers: [], subscriptions: [] } },
    })
    renderPage(HomePage)
    const quotas = await screen.findByRole('region', { name: 'Quotas' })
    fireEvent.click(within(quotas).getByRole('button', { name: 'Actualiser les quotas' }))
    await waitFor(() =>
      expect(calls.some((call) => call.method === 'POST' && call.path === '/usage/provider-quotas/refresh')).toBe(true),
    )
  })
})
