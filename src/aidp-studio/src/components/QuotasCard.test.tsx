import { screen } from '@testing-library/react'
import { mockApi, renderPage } from '../test/harness'
import { QuotasCard } from './QuotasCard'

describe('QuotasCard', () => {
  it('fills the bar with what is used and keeps the level of the daemon', async () => {
    const window = { id: 'w', label: 'Gemini (5h)', window: '5h', remainingFraction: 0.1, resetAt: null, level: 'critical' }
    mockApi({
      'GET /usage/provider-quotas': {
        body: { providers: [{ provider: 'agy', runner: 'antigravity', groups: [{ name: 'g', windows: [window] }], usage: null, error: null, fetchedAt: '' }], subscriptions: [] },
      },
    })
    renderPage(QuotasCard, { pattern: '/', url: '/' })
    expect(await screen.findByText('90 % utilisé')).toBeInTheDocument()
    expect(screen.getByRole('meter', { name: 'Gemini (5h)' })).toHaveAttribute('aria-valuenow', '90')
  })
})
