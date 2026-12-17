import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { apiPut } from '../../api/actions'
import { AutomationsSection } from './SessionOverview'

vi.mock('../../api/actions', () => ({ apiPut: vi.fn(() => Promise.resolve({})) }))
vi.mock('../../api/f1queries', () => ({
  HERMES_CRON_KEY: ['hermes', 'cron'],
  useAutomations: () => ({ data: [] }),
  useHermesCron: () => ({ data: [{ id: 'abc', name: 'watchdog', schedule: 'every 20m', enabled: true, state: 'scheduled', nextRunAt: null, lastRunAt: null, lastStatus: null }] }),
}))

describe('AutomationsSection Hermes switch', () => {
  it('pauses a Hermes job through PUT /hermes/cron/:id and refreshes the list', async () => {
    const client = new QueryClient()
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    render(
      <QueryClientProvider client={client}>
        <AutomationsSection />
      </QueryClientProvider>,
    )
    fireEvent.click(screen.getByRole('switch', { name: 'Mettre en pause watchdog' }))
    await waitFor(() => expect(apiPut).toHaveBeenCalledWith('/hermes/cron/abc', { enabled: false }))
    await waitFor(() => expect(invalidate).toHaveBeenCalledWith({ queryKey: ['hermes', 'cron'] }))
  })
})
