import { beforeEach, describe, expect, it } from 'vitest'
import { favoritesFirst, getUiPrefs, moveProject, orderProjects, resetUiPrefs, setProjectOrder, setSessionAppearance, setSessionGroupMode, shiftProject, toggleFavoriteModel } from './uiPrefs'

beforeEach(() => {
  localStorage.clear()
  resetUiPrefs()
})

describe('uiPrefs store', () => {
  it('defaults, persists and reloads', () => {
    expect(getUiPrefs().sessionGroupMode).toBe('status')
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
