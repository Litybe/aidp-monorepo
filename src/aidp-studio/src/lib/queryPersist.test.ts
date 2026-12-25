import { QueryClient } from '@tanstack/react-query'
import { beforeEach, describe, expect, it } from 'vitest'
import { clearToken, setToken } from '../api/auth'
import { clearPersistedQueryCache, hydrateQueryCache, saveQueryCache } from './queryPersist'

describe('queryPersist', () => {
  beforeEach(() => {
    localStorage.clear()
    clearToken()
  })

  it('round-trips whitelisted queries and skips secondary ones', () => {
    const source = new QueryClient()
    source.setQueryData(['tickets', 'list'], [{ key: 'GH-1' }], { updatedAt: 1000 })
    source.setQueryData(['inbox'], [{ id: 'i1' }], { updatedAt: 1500 })
    source.setQueryData(['sessions', 'list', 'studio-chat,run,flow,pr-fix'], [{ id: 's1' }], { updatedAt: 1200 })
    source.setQueryData(['sessions', 'one', 's1', 'changes'], { files: [] }, { updatedAt: 1300 })
    saveQueryCache(source, () => 2000)

    const target = new QueryClient()
    expect(hydrateQueryCache(target, () => 2500)).toBe(3)
    expect(target.getQueryData(['tickets', 'list'])).toEqual([{ key: 'GH-1' }])
    expect(target.getQueryState(['tickets', 'list'])?.dataUpdatedAt).toBe(1000)
    expect(target.getQueryData(['inbox'])).toEqual([{ id: 'i1' }])
    expect(target.getQueryData(['sessions', 'one', 's1', 'changes'])).toBeUndefined()
  })

  it('expires entries individually by dataUpdatedAt instead of snapshot save time', () => {
    const first = new QueryClient()
    first.setQueryData(['tickets', 'list'], [{ key: 'OLD' }], { updatedAt: 1000 })
    saveQueryCache(first, () => 1000)

    const second = new QueryClient()
    second.setQueryData(['inbox'], [{ id: 'NEW' }], { updatedAt: 1000 + 31 * 60_000 })
    saveQueryCache(second, () => 1000 + 31 * 60_000)

    const target = new QueryClient()
    expect(hydrateQueryCache(target, () => 1000 + 31 * 60_000)).toBe(1)
    expect(target.getQueryData(['tickets', 'list'])).toBeUndefined()
    expect(target.getQueryData(['inbox'])).toEqual([{ id: 'NEW' }])
  })

  it('preserves fresh persisted entries when saving a partial in-memory cache', () => {
    const first = new QueryClient()
    first.setQueryData(['tickets', 'list'], [{ key: 'GH-1' }], { updatedAt: 1000 })
    saveQueryCache(first, () => 1000)

    const second = new QueryClient()
    second.setQueryData(['inbox'], [{ id: 'i1' }], { updatedAt: 2000 })
    saveQueryCache(second, () => 2000)

    const target = new QueryClient()
    expect(hydrateQueryCache(target, () => 2500)).toBe(2)
    expect(target.getQueryData(['tickets', 'list'])).toEqual([{ key: 'GH-1' }])
    expect(target.getQueryData(['inbox'])).toEqual([{ id: 'i1' }])
  })

  it('drops snapshots when the auth token changes and never stores raw tokens', () => {
    setToken('secret-token-a', false)
    const source = new QueryClient()
    source.setQueryData(['projects'], [{ id: 'p1' }], { updatedAt: 1000 })
    saveQueryCache(source, () => 1000)
    expect(localStorage.getItem('aidp-studio.query-cache')).not.toContain('secret-token-a')

    setToken('secret-token-b', false)
    const target = new QueryClient()
    expect(hydrateQueryCache(target, () => 1500)).toBe(0)
    expect(target.getQueryData(['projects'])).toBeUndefined()
  })

  it('clears persisted snapshots on demand and when exceeding the size budget', () => {
    const source = new QueryClient()
    source.setQueryData(['budget', 'dispatcher'], { ok: true }, { updatedAt: 1000 })
    saveQueryCache(source, () => 1000)
    clearPersistedQueryCache()
    expect(localStorage.getItem('aidp-studio.query-cache')).toBeNull()

    const huge = new QueryClient()
    huge.setQueryData(['tickets', 'list'], { blob: 'x'.repeat(600 * 1024) }, { updatedAt: 1000 })
    saveQueryCache(source, () => 1000)
    saveQueryCache(huge, () => 1000)
    expect(localStorage.getItem('aidp-studio.query-cache')).toBeNull()
  })
})
