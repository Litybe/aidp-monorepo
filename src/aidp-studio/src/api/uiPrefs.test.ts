import { beforeEach, describe, expect, it } from 'vitest'
import { mockApi } from '../test/harness'
import { applyColorToSessions, favoritesFirst, getUiPrefs, hydrateSessionAppearance, syncUiPrefs, moveProject, orderProjects, resetUiPrefs, setProjectAppearance, setProjectOrder, setSessionAppearance, setSessionPanelWidth, setSectionFolded, setSessionGroupMode, setSidebarWidth, shiftProject, toggleFavoriteModel } from './uiPrefs'

beforeEach(() => {
  localStorage.clear()
  resetUiPrefs()
})

describe('uiPrefs store', () => {
  it('defaults, persists and reloads', () => {
    expect(getUiPrefs().sessionGroupMode).toBe('date')
    setSessionGroupMode('project')
    setProjectOrder(['b', 'a'])
    resetUiPrefs()
    expect(getUiPrefs().sessionGroupMode).toBe('project')
    expect(getUiPrefs().projectOrder).toEqual(['b', 'a'])
  })

  it('toggles favourite models', () => {
    toggleFavoriteModel('opus')
    expect(getUiPrefs().favoriteModels).toEqual(['opus'])
    toggleFavoriteModel('opus')
    expect(getUiPrefs().favoriteModels).toEqual([])
  })

  it('sets and clears a session appearance', () => {
    setSessionAppearance('s1', { color: 'rose', icon: 'bolt' })
    expect(getUiPrefs().sessionAppearance['s1']).toEqual({ color: 'rose', icon: 'bolt' })
    setSessionAppearance('s1', {})
    expect(getUiPrefs().sessionAppearance['s1']).toBeUndefined()
  })

  it('survives corrupted storage', () => {
    localStorage.setItem('aidp-studio.uiPrefs', '{nope')
    resetUiPrefs()
    expect(getUiPrefs().favoriteModels).toEqual([])
  })
})

describe('project order helpers', () => {
  it('orders known ids first, unknown last', () => {
    expect(orderProjects(['a', 'b', 'c'], ['c', 'a'])).toEqual(['c', 'a', 'b'])
  })
  it('moves one project onto another', () => {
    expect(moveProject(['a', 'b', 'c'], 'a', 'c')).toEqual(['b', 'c', 'a'])
    expect(moveProject(['a', 'b', 'c'], 'c', 'a')).toEqual(['c', 'a', 'b'])
  })
  it('shifts up and down, stopping at the ends', () => {
    expect(shiftProject(['a', 'b', 'c'], 'b', -1)).toEqual(['b', 'a', 'c'])
    expect(shiftProject(['a', 'b', 'c'], 'c', 1)).toEqual(['a', 'b', 'c'])
  })
})

describe('favoritesFirst', () => {
  it('lifts favourites to the top', () => {
    expect(favoritesFirst([{ id: 'a' }, { id: 'b' }, { id: 'c' }], ['c']).map((item) => item.id)).toEqual(['c', 'a', 'b'])
  })
})

describe('daemon sync', () => {
  it('loads the daemon prefs over the local ones, and pushes a change', async () => {
    const calls = mockApi({
      'GET /ui-prefs': { body: { projectOrder: ['b', 'a'], sessionGroupMode: 'project' } },
      'PATCH /ui-prefs': { body: {} },
    })
    await syncUiPrefs()
    expect(getUiPrefs().projectOrder).toEqual(['b', 'a'])
    expect(getUiPrefs().sessionGroupMode).toBe('project')
    toggleFavoriteModel('opus')
    expect(calls.find((call) => call.method === 'PATCH')?.body).toEqual({ favoriteModels: ['opus'] })
  })

  it('hydrates the session look from the daemon list', () => {
    hydrateSessionAppearance([{ id: 's1', color: 'rose', icon: null }, { id: 's2' }])
    expect(getUiPrefs().sessionAppearance).toEqual({ s1: { color: 'rose' } })
  })

  it('clamps and persists the session panel width, and syncs it with the project look', () => {
    const calls = mockApi({ 'PATCH /ui-prefs': { body: {} } })
    setSessionPanelWidth(9999)
    expect(getUiPrefs().sessionPanelWidth).toBe(640)
    setSessionPanelWidth(10)
    expect(getUiPrefs().sessionPanelWidth).toBe(260)
    setProjectAppearance('p1', { color: 'rose', icon: 'bolt' })
    expect(calls.filter((call) => call.method === 'PATCH').map((call) => call.body)).toEqual([{ sessionPanelWidth: 640 }, { sessionPanelWidth: 260 }, { projectAppearance: { p1: { color: 'rose', icon: 'bolt' } } }])
    resetUiPrefs()
    expect(getUiPrefs()).toMatchObject({ sessionPanelWidth: 260, projectAppearance: { p1: { color: 'rose', icon: 'bolt' } } })
    setProjectAppearance('p1', {})
    expect(getUiPrefs().projectAppearance).toEqual({})
  })

  it('applies a project colour to sessions, keeping their icon, and clears it', () => {
    mockApi({ 'PATCH /sessions/s1': { body: {} }, 'PATCH /sessions/s2': { body: {} } })
    setSessionAppearance('s1', { color: 'rose', icon: 'code' })
    applyColorToSessions(['s1', 's2'], 'blue')
    expect(getUiPrefs().sessionAppearance).toEqual({ s1: { color: 'blue', icon: 'code' }, s2: { color: 'blue' } })
    applyColorToSessions(['s1', 's2'], undefined)
    expect(getUiPrefs().sessionAppearance).toEqual({ s1: { icon: 'code' } })
  })

  it('clamps and persists the sidebar width, keeps the date mode and fold state', () => {
    setSidebarWidth(9999)
    expect(getUiPrefs().sidebarWidth).toBe(420)
    setSidebarWidth(50)
    expect(getUiPrefs().sidebarWidth).toBe(200)
    setSidebarWidth(300)
    setSessionGroupMode('date')
    setSectionFolded('date:older', false)
    resetUiPrefs()
    expect(getUiPrefs()).toMatchObject({ sidebarWidth: 300, sessionGroupMode: 'date', collapsedSections: { 'date:older': false } })
  })
})
