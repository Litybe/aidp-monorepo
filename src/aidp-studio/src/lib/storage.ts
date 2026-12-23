import { useState } from 'react'

/** The stored text, or null when there is none or `localStorage` is blocked. */
export function readStored(key: string): string | null {
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}

/** Keeps `value` (`null` removes it); with `localStorage` blocked or full, the choice lasts for this page only. */
export function writeStored(key: string, value: string | null): void {
  try {
    if (value === null) localStorage.removeItem(key)
    else localStorage.setItem(key, value)
  } catch {
    // Private window, blocked storage or quota: nothing is kept.
  }
}

/** The stored JSON, not validated; null when it is absent or unreadable. */
export function readStoredJson(key: string): unknown {
  try {
    return JSON.parse(readStored(key) ?? 'null') as unknown
  } catch {
    return null
  }
}

export interface Listeners {
  subscribe: (listener: () => void) => () => void
  emit: () => void
}

/** The subscribers of a module-level value read with `useSyncExternalStore`. */
export function createListeners(): Listeners {
  const listeners = new Set<() => void>()
  return {
    subscribe: (listener) => {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    emit: () => {
      for (const listener of listeners) listener()
    },
  }
}

/** A component state kept as JSON; `parse` repairs whatever is stored. */
export function useStored<T>(key: string, parse: (raw: string | null) => T): [T, (next: T | ((prev: T) => T)) => void] {
  const [value, setValue] = useState<T>(() => parse(readStored(key)))
  const set = (next: T | ((prev: T) => T)) => {
    setValue((prev) => {
      const resolved = typeof next === 'function' ? (next as (prev: T) => T)(prev) : next
      writeStored(key, JSON.stringify(resolved))
      return resolved
    })
  }
  return [value, set]
}
