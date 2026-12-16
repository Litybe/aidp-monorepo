import { tauri } from '../desk/native'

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
  if (IS_DESK && EMBEDDED) return `${deskDaemonUrl}/api`
  return IS_ANDROID ? `${memory ?? getServerUrl() ?? ''}/api` : '/api'
}

/** Build mode `desk` (embedded in the shell, own origin): the daemon address comes from the shell's `desk_info` command. */
const EMBEDDED = import.meta.env.MODE === 'desk'
/** Inside the Desk shell: the embedded build, or the daemon's web build loaded by the shell (detected at runtime, same-origin API). */
export const IS_DESK = EMBEDDED || tauri() !== undefined
let deskDaemonUrl = 'http://127.0.0.1:3001'
const DESK_INFO_TIMEOUT_MS = 2000

/** Call once before the first request; keeps the default address outside the Tauri shell (or when it does not answer in time). */
export async function initDeskBase(): Promise<string | null> {
  if (!IS_DESK) return null
  try {
    const info = await Promise.race([
      tauri()?.core?.invoke<{ daemonUrl: string; token?: string | null }>('desk_info'),
      new Promise<undefined>((resolve) => setTimeout(resolve, DESK_INFO_TIMEOUT_MS)),
    ])
    if (info?.daemonUrl) deskDaemonUrl = info.daemonUrl
    return info?.token || null
  } catch {
    // Keep the default address.
    return null
  }
}

export function hasServerUrl(): boolean {
  return (memory ?? getServerUrl()) !== null
}
