import { QueryClient } from '@tanstack/react-query'
import { mockApi } from '../test/harness'
import { prefetchIssue, prefetchPage } from './loaders'

describe('prefetchPage', () => {
  it('starts the main queries of the board once, skipping fresh data', async () => {
    const calls = mockApi({ 'GET /tickets': { body: [] }, 'GET /queue': { body: [] } })
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Number.POSITIVE_INFINITY } } })
    prefetchPage('/board', client)
    await client.isFetching()
    await vi.waitFor(() => expect(client.getQueryState(['tickets', 'list'])?.status).toBe('success'))
    prefetchPage('/board', client)
    await vi.waitFor(() => expect(client.getQueryState(['queue', 'list'])?.status).toBe('success'))
    expect(calls.filter((call) => call.path === '/tickets')).toHaveLength(1)
    expect(calls.filter((call) => call.path === '/queue')).toHaveLength(1)
  })

  it('ignores a page without loader', () => {
    expect(() => prefetchPage('/nowhere', new QueryClient())).not.toThrow()
  })

  it('prefetches an issue ticket and only asks the flow when one is active', async () => {
    const calls = mockApi({
      'GET /tickets/GH-7': { body: { ticket: { key: 'GH-7', summary: 'S', status: 'todo' }, body: '' } },
      'GET /tickets/GH-8': { body: { ticket: { key: 'GH-8', summary: 'S', status: 'in-progress' }, body: '' } },
      'GET /flows/GH-8': { body: { key: 'GH-8', status: 'running', def: { id: 'd', version: 1, steps: [] }, steps: {} } },
    })
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Number.POSITIVE_INFINITY } } })
    prefetchIssue('GH-7', client, false)
    prefetchIssue('GH-8', client, true)
    await vi.waitFor(() => expect(client.getQueryState(['tickets', 'one', 'GH-7'])?.status).toBe('success'))
    await vi.waitFor(() => expect(client.getQueryState(['flow', 'GH-8'])?.status).toBe('success'))
    expect(calls.some((call) => call.path === '/flows/GH-7')).toBe(false)
    expect(calls.some((call) => call.path === '/flows/GH-8')).toBe(true)
  })
})
