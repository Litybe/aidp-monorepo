import { CHORD_MS, isEditable, resolveShortcut } from './shortcuts'

const key = (k: string, over: Partial<KeyboardEvent> = {}) => ({ key: k, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...over })

describe('resolveShortcut history and undo', () => {
  it('maps Alt+arrows to back / forward', () => {
    expect(resolveShortcut(key('ArrowLeft', { altKey: true }), null, 0)).toEqual({ kind: 'back' })
    expect(resolveShortcut(key('ArrowRight', { altKey: true }), null, 0)).toEqual({ kind: 'forward' })
    expect(resolveShortcut(key('ArrowLeft'), null, 0)).toBeNull()
  })

  it('maps Ctrl+Z to undo, Ctrl+Y and Ctrl+Shift+Z to redo', () => {
    expect(resolveShortcut(key('z', { ctrlKey: true }), null, 0)).toEqual({ kind: 'undo' })
    expect(resolveShortcut(key('y', { ctrlKey: true }), null, 0)).toEqual({ kind: 'redo' })
    expect(resolveShortcut(key('Z', { ctrlKey: true, shiftKey: true }), null, 0)).toEqual({ kind: 'redo' })
    expect(resolveShortcut(key('z', { metaKey: true }), null, 0)).toEqual({ kind: 'undo' })
  })
})

describe('resolveShortcut', () => {
  it('opens the palette on Ctrl K, Cmd K, / and ?', () => {
    expect(resolveShortcut(key('k', { ctrlKey: true }), null, 0)).toEqual({ kind: 'palette' })
    expect(resolveShortcut(key('K', { metaKey: true }), null, 0)).toEqual({ kind: 'palette' })
    expect(resolveShortcut(key('/'), null, 0)).toEqual({ kind: 'palette' })
    expect(resolveShortcut(key('?', { shiftKey: true }), null, 0)).toEqual({ kind: 'palette' })
    expect(resolveShortcut(key('f', { ctrlKey: true, shiftKey: true }), null, 0)).toEqual({ kind: 'go', to: '/search' })
  })

  it('navigates on g then a page key, within the chord window only', () => {
    expect(resolveShortcut(key('g'), null, 1000)).toEqual({ kind: 'chord' })
    expect(resolveShortcut(key('b'), 1000, 1000 + CHORD_MS)).toEqual({ kind: 'go', to: '/board' })
    expect(resolveShortcut(key('i'), 1000, 1000 + CHORD_MS + 1)).toBeNull()
    expect(resolveShortcut(key('$'), 1000, 1200)).toEqual({ kind: 'go', to: '/budget' })
    expect(resolveShortcut(key('h'), 1000, 1200)).toEqual({ kind: 'go', to: '/' })
  })

  it('leaves modified keys and plain letters alone', () => {
    expect(resolveShortcut(key('b', { altKey: true }), 1000, 1100)).toBeNull()
    expect(resolveShortcut(key('b'), null, 0)).toBeNull()
  })
})

describe('isEditable', () => {
  it('treats fields and dialogs as typing surfaces', () => {
    const input = document.createElement('input')
    const dialog = document.createElement('div')
    dialog.setAttribute('role', 'dialog')
    const inside = document.createElement('button')
    dialog.append(inside)
    expect(isEditable(input)).toBe(true)
    expect(isEditable(inside)).toBe(true)
    expect(isEditable(document.createElement('div'))).toBe(false)
    expect(isEditable(null)).toBe(false)
  })
})
