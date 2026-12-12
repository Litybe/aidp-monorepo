import { useSyncExternalStore } from 'react'

export type Theme = 'dark' | 'light'

const STORAGE_KEY = 'aidp-studio.theme'
const listeners = new Set<() => void>()

function readStored(): Theme | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY)
    return value === 'dark' || value === 'light' ? value : null
  } catch {
    return null
  }
}

function systemTheme(): Theme {
  return window.matchMedia?.('(prefers-color-scheme: light)')?.matches ? 'light' : 'dark'
}

export function getTheme(): Theme {
  return readStored() ?? systemTheme()
}

function applyTheme(theme: Theme): void {
  document.documentElement.dataset['theme'] = theme
}

export function setTheme(theme: Theme): void {
  try {
    localStorage.setItem(STORAGE_KEY, theme)
  } catch {
    // Storage disabled: apply for the current page only.
  }
  applyTheme(theme)
  for (const listener of listeners) listener()
}

export function toggleTheme(): Theme {
  const next: Theme = getTheme() === 'dark' ? 'light' : 'dark'
  setTheme(next)
  return next
}

let initialized = false

/** Apply theme before first render and follow OS changes until the user picks one. */
export function initTheme(): void {
  applyTheme(getTheme())
  if (initialized) return
  initialized = true
  const media = window.matchMedia?.('(prefers-color-scheme: light)')
  media?.addEventListener?.('change', () => {
    if (readStored() !== null) return
    applyTheme(systemTheme())
    for (const listener of listeners) listener()
  })
}

const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function useTheme(): Theme {
  return useSyncExternalStore(subscribe, getTheme, () => 'dark')
}