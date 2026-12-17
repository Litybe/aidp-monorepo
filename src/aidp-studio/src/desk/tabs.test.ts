import { describe, expect, it } from 'vitest'
import { activateTab, attachTab, closeOthers, closeTab, detachTab, followRoute, initialTabs, isSafeRoute, dragEndAction, dropBefore, moveTab, openTab, type TabsState } from './tabs'

const paths = (state: TabsState) => state.tabs.map((tab) => tab.path)
const idAt = (state: TabsState, index: number): string => {
  const tab = state.tabs[index]
  if (!tab) throw new Error(`no tab ${index}`)
  return tab.id
}
const activePath = (state: TabsState) => state.tabs.find((tab) => tab.id === state.activeId)?.path

function three(): TabsState {
  return openTab(openTab(initialTabs('/', 'Accueil'), '/board', 'Board'), '/inbox', 'Inbox')
}

describe('desk tabs', () => {
  it('opens a tab and activates it', () => {
    const state = three()
    expect(paths(state)).toEqual(['/', '/board', '/inbox'])
    expect(activePath(state)).toBe('/inbox')
  })

  it('switches only to an existing tab', () => {
    const state = three()
    expect(activateTab(state, idAt(state, 0)).activeId).toBe(idAt(state, 0))
    expect(activateTab(state, 'nope')).toBe(state)
  })

  it('closes a tab: the left neighbour takes over, others keep the active one', () => {
    const state = three()
    const [a, b, c] = [idAt(state, 0), idAt(state, 1), idAt(state, 2)]
    expect(closeTab(state, c).activeId).toBe(b)
    expect(closeTab(activateTab(state, a), a).activeId).toBe(b)
    expect(closeTab(state, a).activeId).toBe(c)
    expect(closeTab(state, 'nope')).toBe(state)
    const single = initialTabs('/', 'x')
    expect(closeTab(single, idAt(single, 0)).tabs).toEqual([])
  })

  it('closes the others', () => {
    const state = three()
    const kept = closeOthers(state, idAt(state, 1))
    expect(paths(kept)).toEqual(['/board'])
    expect(kept.activeId).toBe(idAt(state, 1))
  })

  it('reorders tabs', () => {
    const state = three()
    const [a, b, c] = [idAt(state, 0), idAt(state, 1), idAt(state, 2)]
    expect(paths(moveTab(state, c, a))).toEqual(['/inbox', '/', '/board'])
    expect(paths(moveTab(state, a, null))).toEqual(['/board', '/inbox', '/'])
    expect(moveTab(state, a, a)).toBe(state)
    expect(moveTab(state, b, 'nope')).toBe(state)
  })

  it('detaches a tab, but never the only one', () => {
    const state = three()
    const out = detachTab(state, idAt(state, 1))
    expect(out.tab?.path).toBe('/board')
    expect(paths(out.state)).toEqual(['/', '/inbox'])
    const single = initialTabs('/', 'x')
    expect(detachTab(single, idAt(single, 0))).toEqual({ state: single, tab: null })
  })

  it('attaches a received tab and activates it', () => {
    const state = attachTab(initialTabs('/', 'Accueil'), '/sessions/s1', 'Alpha')
    expect(state.tabs.at(-1)).toMatchObject({ path: '/sessions/s1', title: 'Alpha' })
    expect(state.activeId).toBe(idAt(state, 1))
  })

  it('makes the active tab follow the route', () => {
    const state = three()
    const next = followRoute(state, '/board?x=1', 'Board')
    expect(activePath(next)).toBe('/board?x=1')
    expect(next.tabs[0]?.path).toBe('/')
    expect(followRoute(next, '/board?x=1', 'Board')).toBe(next)
  })

  it('detects a drag that leaves the bar', () => {
    const bar = { top: 0, bottom: 32 }
    const view = { width: 1000, height: 700 }
    expect(dragEndAction({ x: 300, y: 20, dropEffect: 'move' }, bar, view)).toBe('stay')
    expect(dragEndAction({ x: 300, y: 70, dropEffect: 'none' }, bar, view)).toBe('stay')
    expect(dragEndAction({ x: 300, y: 80, dropEffect: 'none' }, bar, view)).toBe('leave')
    expect(dragEndAction({ x: 1200, y: 10, dropEffect: 'none' }, bar, view)).toBe('leave')
    expect(dragEndAction({ x: -5, y: 10, dropEffect: 'none' }, bar, view)).toBe('leave')
    // WebView2 outside the window: none at 0,0, the shell checks the real cursor
    expect(dragEndAction({ x: 0, y: 0, dropEffect: 'none' }, bar, view)).toBe('probe')
  })

  it('finds the tab a dragged tab lands before', () => {
    const tabs = three().tabs
    const [a, b, c] = tabs.map((tab) => tab.id)
    expect(dropBefore(tabs, b!, 110, 100, 100)).toBe(b)
    expect(dropBefore(tabs, b!, 160, 100, 100)).toBe(c)
    expect(dropBefore(tabs, c!, 260, 200, 100)).toBeNull()
    expect(dropBefore(tabs, a!, 5, 0, 100)).toBe(a)
  })

  it('accepts only in-app routes from outside', () => {
    expect(isSafeRoute('/sessions/a?b=1')).toBe(true)
    for (const bad of ['sessions', '//evil.com', '/http://x', '/a b', '/a\\b', 42, null]) expect(isSafeRoute(bad)).toBe(false)
  })
})
