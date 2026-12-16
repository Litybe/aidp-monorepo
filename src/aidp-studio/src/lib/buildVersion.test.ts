import { apiGet } from '../api/client'
import { BUILD_VERSION, reloadIfStale } from './buildVersion'

vi.mock('../api/client', () => ({ apiGet: vi.fn() }))

describe('reloadIfStale', () => {
  const reload = vi.fn()
  beforeEach(() => {
    sessionStorage.clear()
    reload.mockClear()
    vi.stubGlobal('location', { reload })
  })
  afterEach(() => vi.unstubAllGlobals())

  it('does nothing when the daemon runs the build version', async () => {
    vi.mocked(apiGet).mockResolvedValue({ version: BUILD_VERSION })
    expect(await reloadIfStale()).toBe(false)
    expect(reload).not.toHaveBeenCalled()
  })

  it('reloads once per daemon version, never in a loop', async () => {
    vi.mocked(apiGet).mockResolvedValue({ version: '99.0.0' })
    expect(await reloadIfStale()).toBe(true)
    expect(await reloadIfStale()).toBe(false)
    expect(reload).toHaveBeenCalledTimes(1)
    vi.mocked(apiGet).mockResolvedValue({ version: '99.0.1' })
    expect(await reloadIfStale()).toBe(true)
    expect(reload).toHaveBeenCalledTimes(2)
  })

  it('ignores an unreachable daemon', async () => {
    vi.mocked(apiGet).mockRejectedValue(new Error('down'))
    expect(await reloadIfStale()).toBe(false)
  })
})
