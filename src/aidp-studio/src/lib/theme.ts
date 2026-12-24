import { useSyncExternalStore } from 'react'
import { sweep } from './motion'
import { createListeners, readStored, writeStored } from './storage'

export type Theme = 'dark' | 'light'

const STORAGE_KEY = 'aidp-studio.theme'
const { subscribe, emit } = createListeners()

function storedTheme(): Theme | null {
  const value = readStored(STORAGE_KEY)
  return value === 'dark' || value === 'light' ? value : null
}

function systemTheme(): Theme {
  return window.matchMedia?.('(prefers-color-scheme: light)')?.matches ? 'light' : 'dark'
}

export function getTheme(): Theme {
  return storedTheme() ?? systemTheme()
}

function applyTheme(theme: Theme): void {
  document.documentElement.dataset['theme'] = theme
}

export function setTheme(theme: Theme): void {
  const changed = theme !== getTheme()
  writeStored(STORAGE_KEY, theme)
  if (changed) sweep(() => applyTheme(theme))
  else applyTheme(theme)
  emit()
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
    if (storedTheme() !== null) return
    applyTheme(systemTheme())
    emit()
  })
}

export function useTheme(): Theme {
  return useSyncExternalStore(subscribe, getTheme, () => 'dark')
}
