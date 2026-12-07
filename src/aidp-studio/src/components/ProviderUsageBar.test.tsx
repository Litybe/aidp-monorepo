import { screen } from '@testing-library/react'
import { mockApi, renderPage } from '../test/harness'
import { ProviderUsageBar } from './ProviderUsageBar'

describe('ProviderUsageBar', () => {
  it('shows Claude 5h/7j and the aggregated Antigravity windows', async () => {
    mockApi({
      'GET /dispatcher/budget': {
        body: {
          verdict: { verdict: 'allow', why: '', limit5h: 0.8, limit7d: 0.9, maxLaunches: 2 },
          live: {
            fiveHour: { utilization: 0.25, resetsAt: '2099-01-01T12:00:00Z' },
            sevenDay: { utilization: 0.4, resetsAt: '2099-01-05T12:00:00Z' },
          },
        },
      },
      'GET /usage/provider-quotas': {
        body: {
          providers: [],
          subscriptions: [
            {
              subscription: 'antigravity',
              fiveHour: { label: 'Pro', window: 'Gemini (5h)', usedPercent: 90, remainingFraction: 0.1, resetsAt: null, level: 'critical' },
              weekly: { label: 'Pro', window: 'weekly', usedPercent: 55, remainingFraction: 0.45, resetsAt: null, level: 'ok' },
              error: null,
            },
          ],
        },
      },
    })
    renderPage(ProviderUsageBar, { pattern: '/', url: '/' })
    expect(await screen.findByText('Claude')).toBeInTheDocument()
    expect(await screen.findByText('25%')).toBeInTheDocument()
    expect(await screen.findByText('Antigravity')).toBeInTheDocument()
    expect(await screen.findByText('90%')).toBeInTheDocument()
    expect(await screen.findByText('55%')).toBeInTheDocument()
    expect(screen.queryByText('Free LLM')).toBeNull()
  })
})
