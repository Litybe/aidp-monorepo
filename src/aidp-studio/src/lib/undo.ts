import { showToast } from './toast'

/** One reversible app action: what to say, how to undo it, how to redo it. */
export interface UndoEntry {
  label: string
  undo: () => unknown
  redo: () => unknown
}

export interface UndoStack {
  undo: readonly UndoEntry[]
  redo: readonly UndoEntry[]
}

export const MAX_UNDO = 50
export const EMPTY_STACK: UndoStack = { undo: [], redo: [] }

/** A new action is undoable and clears the redo side. The oldest entry leaves past MAX_UNDO. */
export function pushEntry(stack: UndoStack, entry: UndoEntry): UndoStack {
  return { undo: [...stack.undo, entry].slice(-MAX_UNDO), redo: [] }
}

export function popUndo(stack: UndoStack): { stack: UndoStack; entry: UndoEntry } | null {
  const entry = stack.undo[stack.undo.length - 1]
  if (!entry) return null
  return { entry, stack: { undo: stack.undo.slice(0, -1), redo: [...stack.redo, entry] } }
}

export function popRedo(stack: UndoStack): { stack: UndoStack; entry: UndoEntry } | null {
  const entry = stack.redo[stack.redo.length - 1]
  if (!entry) return null
  return { entry, stack: { undo: [...stack.undo, entry], redo: stack.redo.slice(0, -1) } }
}

let stack = EMPTY_STACK

/** Registers a reversible action that has just been done, and offers an inline Undo toast. */
export function recordUndo(entry: UndoEntry): void {
  stack = pushEntry(stack, entry)
  showToast(entry.label, { undo: () => void undoLast() })
}

async function apply(popped: ReturnType<typeof popUndo>, verb: 'Annulé' | 'Rétabli', run: 'undo' | 'redo'): Promise<void> {
  if (!popped) return
  stack = popped.stack
  try {
    await popped.entry[run]()
    showToast(`${verb} : ${popped.entry.label}`)
  } catch (error) {
    showToast(`${verb === 'Annulé' ? 'Annulation' : 'Rétablissement'} impossible : ${error instanceof Error ? error.message : String(error)}`)
  }
}

export async function undoLast(): Promise<void> {
  const popped = popUndo(stack)
  if (!popped) return showToast('Rien à annuler')
  await apply(popped, 'Annulé', 'undo')
}

export async function redoLast(): Promise<void> {
  const popped = popRedo(stack)
  if (!popped) return showToast('Rien à rétablir')
  await apply(popped, 'Rétabli', 'redo')
}

export const canUndo = (): boolean => stack.undo.length > 0
export const canRedo = (): boolean => stack.redo.length > 0
