import { screen } from '@testing-library/react'
import { mockApi, renderPage } from '../test/harness'
import { ProviderUsageBar } from './ProviderUsageBar'

describe('ProviderUsageBar', () => {
  it('shows Claude 5h/7j, Antigravity and Free LLM only', async () => {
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
          providers: [
            {
              provider: 'antigravity',
              runner: 'antigravity',
              groups: [{ name: 'Gemini', windows: [{ id: 'a', label: 'Pro', window: '5h', remainingFraction: 0.4, resetAt: null }] }],
              usage: null,
              error: null,
              fetchedAt: '2026-12-02T09:00:00Z',
            },
            {
              provider: 'hermes-agy',
              runner: 'hermes',
              groups: [{ name: 'Antigravity subscription', windows: [{ id: 'b', label: 'Pro', window: 'Gemini (5h)', remainingFraction: 0.1, resetAt: null }] }],
              usage: null,
              error: null,
              fetchedAt: '2026-12-02T09:00:00Z',
            },
            {
              provider: 'gemini',
              runner: 'gemini',
              groups: [{ name: 'Gemini', windows: [{ id: 'c', label: 'Pro', window: 'daily', remainingFraction: 0.5, resetAt: null }] }],
              usage: null,
              error: null,
              fetchedAt: '2026-12-02T09:00:00Z',
            },
            {
              provider: 'free',
              runner: 'claude',
              groups: [],
              usage: { period: 'month', requests: 12, tokens: 3400, requestCap: null, tokenCap: null },
              error: null,
              fetchedAt: '2026-12-02T09:00:00Z',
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
    expect(screen.queryByText('Gemini')).toBeNull()
    expect(await screen.findByText('Free LLM')).toBeInTheDocument()
    expect(await screen.findByText(/12 req/)).toBeInTheDocument()
  })
})
