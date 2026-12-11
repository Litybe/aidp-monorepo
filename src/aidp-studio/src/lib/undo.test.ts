import { EMPTY_STACK, MAX_UNDO, popRedo, popUndo, pushEntry, type UndoEntry } from './undo'

const entry = (label: string): UndoEntry => ({ label, undo: () => undefined, redo: () => undefined })

describe('undo stack', () => {
  it('undoes then redoes in order', () => {
    const s = pushEntry(pushEntry(EMPTY_STACK, entry('a')), entry('b'))
    const u = popUndo(s)
    expect(u?.entry.label).toBe('b')
    expect(popUndo(u!.stack)?.entry.label).toBe('a')
    expect(popRedo(u!.stack)?.entry.label).toBe('b')
  })

  it('returns null when empty', () => {
    expect(popUndo(EMPTY_STACK)).toBeNull()
    expect(popRedo(EMPTY_STACK)).toBeNull()
  })

  it('clears redo on a new action', () => {
    const undone = popUndo(pushEntry(EMPTY_STACK, entry('a')))!.stack
    expect(undone.redo).toHaveLength(1)
    expect(pushEntry(undone, entry('b')).redo).toHaveLength(0)
  })

  it('keeps at most MAX_UNDO entries, dropping the oldest', () => {
    let s = EMPTY_STACK
    for (let i = 0; i < MAX_UNDO + 5; i++) s = pushEntry(s, entry(String(i)))
    expect(s.undo).toHaveLength(MAX_UNDO)
    expect(s.undo[0]?.label).toBe('5')
  })
})
