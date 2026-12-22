import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { apiPut } from '../../api/http'
import type { SessionElement } from '../../api/generated/SessionElement'
import { AutomationsSection, ElementsSection } from './SessionOverview'

vi.mock('../../api/http', async (original) => ({ ...(await original<object>()), apiPut: vi.fn(() => Promise.resolve({})) }))
vi.mock('../../api/actions', () => ({ downloadAuthUrl: vi.fn(), sessionFileUrl: (id: string, path: string) => `/${id}/${path}` }))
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

describe('ElementsSection', () => {
  const elements = [
    { kind: 'image', name: 'shot.png', target: 'W:/x/shot.png' },
    { kind: 'file', name: 'notes.md', target: 'W:/x/notes.md' },
  ] as SessionElement[]
  it('filters live and offers quick actions (download for files and images)', () => {
    render(<ElementsSection elements={elements} onOpen={() => undefined} sessionId="s" />)
    expect(screen.getAllByRole('button', { name: 'Télécharger' })).toHaveLength(2)
    fireEvent.change(screen.getByPlaceholderText('Filtrer…'), { target: { value: 'NOTES' } })
    expect(screen.queryByText('shot.png')).toBeNull()
    expect(screen.getByText('notes.md')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Copier le chemin' })).toBeTruthy()
    expect(screen.getAllByRole('button', { name: 'Télécharger' })).toHaveLength(1)
  })
})
