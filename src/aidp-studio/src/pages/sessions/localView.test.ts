import { expect, it, vi } from 'vitest'
import { apiPost } from '../../api/http'
import { localViewUrl } from './localView'

vi.mock('../../api/http', () => ({ apiPost: vi.fn(() => Promise.resolve({ url: '/api/local-view/tok/page.html' })) }))

it('registers the file alone and keeps the fragment on its address', async () => {
  expect(await localViewUrl('W:/c#/page.html#dark,pc')).toMatch(/\/api\/local-view\/tok\/page\.html#dark,pc$/)
  expect(apiPost).toHaveBeenCalledWith('/local-view', { path: 'W:/c#/page.html' })
})
