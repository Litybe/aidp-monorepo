import { useSyncExternalStore } from 'react'
import { createListeners } from './storage'

export interface Toast {
  id: number
  text: string
  undo?: () => void
}

export const TOAST_MS = 5000
let toasts: readonly Toast[] = []
let nextId = 1
const listeners = createListeners()

function show(next: readonly Toast[]): void {
  toasts = next
  listeners.emit()
}

/** A discreet message that leaves by itself after 5 s (one timeout per toast, no interval). */
export function showToast(text: string, options?: { undo?: () => void }): void {
  const id = nextId++
  const toast: Toast = options?.undo ? { id, text, undo: options.undo } : { id, text }
  show([...toasts, toast])
  setTimeout(() => dismissToast(id), TOAST_MS)
}

export function dismissToast(id: number): void {
  show(toasts.filter((toast) => toast.id !== id))
}

export function useToasts(): readonly Toast[] {
  return useSyncExternalStore(listeners.subscribe, () => toasts)
}
