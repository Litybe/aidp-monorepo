import { describe, expect, it } from 'vitest'
import { gridSize, keyAction, runStyle, visibleTabs, type DeskTab } from './deskTerm'

const key = (k: string, mods: Partial<{ ctrlKey: boolean; altKey: boolean; shiftKey: boolean; metaKey: boolean; altGraph: boolean }> = {}) =>
  keyAction({ key: k, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods })

describe('keyAction', () => {
  it('sends printable keys as text, named keys as key events', () => {
    expect(key('a')).toEqual({ kind: 'text', data: 'a' })
    expect(key('é')).toEqual({ kind: 'text', data: 'é' })
    expect(key('Enter')).toEqual({ kind: 'key', key: { key: 'Enter', ctrl: false, alt: false, shift: false } })
    expect(key('c', { ctrlKey: true })).toEqual({ kind: 'key', key: { key: 'c', ctrl: true, alt: false, shift: false } })
  })

  it('keeps AltGr characters as text and ignores bare modifiers', () => {
    expect(key('@', { ctrlKey: true, altKey: true, altGraph: true })).toEqual({ kind: 'text', data: '@' })
    expect(key('Shift')).toBeNull()
    expect(key('a', { metaKey: true })).toBeNull()
  })

  it('leaves keys the shell cannot map to the browser', () => {
    expect(key('F13')).toBeNull()
    expect(key('9', { ctrlKey: true })).toBeNull()
    expect(key('ContextMenu')).toBeNull()
    expect(key('F2', { ctrlKey: true })).toEqual({ kind: 'key', key: { key: 'F2', ctrl: true, alt: false, shift: false } })
    expect(key('-', { ctrlKey: true })).toEqual({ kind: 'key', key: { key: '-', ctrl: true, alt: false, shift: false } })
    expect(key('Backspace', { altKey: true })).toEqual({ kind: 'key', key: { key: 'Backspace', ctrl: false, alt: true, shift: false } })
  })

  it('maps Ctrl+Shift+C/V to copy and paste', () => {
    expect(key('C', { ctrlKey: true, shiftKey: true })).toEqual({ kind: 'copy' })
    expect(key('V', { ctrlKey: true, shiftKey: true })).toEqual({ kind: 'paste' })
  })
})

describe('layout and size', () => {
  const tabs: DeskTab[] = [1, 2, 3, 4, 5].map((id) => ({ id, kind: 'shell', title: `t${id}`, cwd: '' }))

  it('shows the page of tabs that holds the active one', () => {
    expect(visibleTabs(tabs, 3, 'one').map((t) => t.id)).toEqual([3])
    expect(visibleTabs(tabs, 3, 'two').map((t) => t.id)).toEqual([3, 4])
    expect(visibleTabs(tabs, 5, 'grid').map((t) => t.id)).toEqual([5])
    expect(visibleTabs(tabs, 2, 'grid').map((t) => t.id)).toEqual([1, 2, 3, 4])
  })

  it('derives cols and rows from the box', () => {
    expect(gridSize(805, 510, 8, 17)).toEqual({ cols: 100, rows: 30 })
    expect(gridSize(1, 1, 8, 17)).toEqual({ cols: 2, rows: 1 })
    expect(gridSize(100, 100, 0, 17)).toEqual({ cols: 100, rows: 30 })
  })

  it('styles runs', () => {
    expect(runStyle({ t: 'x', fg: '#fff', f: 1 | 4 })).toMatchObject({ color: '#fff', fontWeight: 700, textDecoration: 'underline' })
    expect(runStyle({ t: 'x' })).toMatchObject({ fontWeight: undefined, opacity: undefined })
  })
})
