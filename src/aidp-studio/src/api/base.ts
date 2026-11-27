/** Build mode `android` (`vite build --mode android`): the APK is not served by the daemon, so it talks to a LAN address. */
export const IS_ANDROID = import.meta.env.MODE === 'android'

const STORAGE_KEY = 'aidp-studio.server'
let memory: string | null = null

/** `http(s)://host[:port]` without trailing slash; null when it is not an http(s) URL. */
export function normalizeServerUrl(raw: string): string | null {
  try {
    const url = new URL(raw.trim())
    if (url.protocol !== 'http:' && url.protocol !== 'https:') return null
    return url.href.replace(/\/+$/, '')
  } catch {
    return null
  }
}

export function getServerUrl(): string | null {
  try {
    return localStorage.getItem(STORAGE_KEY)
  } catch {
    return null
  }
}

export function setServerUrl(url: string): void {
  try {
    localStorage.setItem(STORAGE_KEY, url)
  } catch {
    // Storage disabled: the address lasts for this page only.
  }
  memory = url
}

/** Every route goes through the same origin (the daemon, or the Vite proxy in dev); in android mode, through the stored daemon address. */
export function apiBase(): string {
  return IS_ANDROID ? `${memory ?? getServerUrl() ?? ''}/api` : '/api'
}

export function hasServerUrl(): boolean {
  return (memory ?? getServerUrl()) !== null
}
