import { fireEvent, screen, waitFor } from '@testing-library/react'
import { mockApi, renderPage } from '../test/harness'
import { QuotaBubble } from './QuotaBubble'

const window = (usedPercent: number, resetsAt: string | null) => ({ label: '', window: '', usedPercent, remainingFraction: 1 - usedPercent / 100, resetsAt, level: 'warn' })

describe('QuotaBubble', () => {
  it('shows the most used window that has not reset, and every window on a tap', async () => {
    mockApi({
      'GET /dispatcher/budget': {
        body: {
          verdict: { verdict: 'allow', why: '', limit5h: 0.8, limit7d: 0.9, maxLaunches: 2 },
          live: {
            fiveHour: { utilization: 0.99, resetsAt: '2020-01-01T12:00:00Z', level: 'critical' },
            sevenDay: { utilization: 0.4, resetsAt: '2099-01-05T12:00:00Z', level: 'ok' },
          },
        },
      },
      'GET /usage/provider-quotas': {
        body: {
          providers: [],
          subscriptions: [
            { subscription: 'antigravity', fiveHour: window(5, null), weekly: window(81, '2099-01-05T12:00:00Z'), error: null },
            { subscription: 'autre', fiveHour: null, weekly: null, error: 'non connecté' },
          ],
        },
      },
    })
    renderPage(QuotaBubble, { pattern: '/', url: '/' })
    fireEvent.click(await screen.findByRole('button', { name: 'Quotas : Antigravity · 7 j, 81 % utilisé' }))
    for (const name of ['Claude · 5 h', 'Claude · 7 j', 'Antigravity · 5 h', 'Antigravity · 7 j']) {
      expect(await screen.findByRole('meter', { name })).toBeInTheDocument()
    }
    expect(screen.getByText('non connecté')).toBeInTheDocument()
  })

  it('offers a quota refresh button inside the quotas panel', async () => {
    const calls = mockApi({
      'GET /dispatcher/budget': {
        body: {
          verdict: { verdict: 'allow', why: '', limit5h: 0.8, limit7d: 0.9, maxLaunches: 2 },
          live: {
            fiveHour: { utilization: 0.5, resetsAt: '2099-01-01T12:00:00Z', level: 'ok' },
            sevenDay: { utilization: 0.2, resetsAt: '2099-01-05T12:00:00Z', level: 'ok' },
          },
        },
      },
      'GET /usage/provider-quotas': { body: { providers: [], subscriptions: [] } },
      'POST /usage/provider-quotas/refresh': { body: { providers: [], subscriptions: [] } },
    })
    renderPage(QuotaBubble, { pattern: '/', url: '/' })
    fireEvent.click(await screen.findByRole('button', { name: 'Quotas : Claude · 5 h, 50 % utilisé' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Actualiser les quotas' }))
    await waitFor(() =>
      expect(calls.some((call) => call.method === 'POST' && call.path === '/usage/provider-quotas/refresh')).toBe(true),
    )
  })
})
