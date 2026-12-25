import { useSyncExternalStore } from 'react'
import { createListeners, readStored, writeStored } from '../lib/storage'
import { apiBase, hasServerUrl, IS_ANDROID } from './base'

const STORAGE_KEY = 'aidp-studio.token'

/**
 * The UI token (`AIDP_UI_TOKEN`) for off-loopback access. Memory first; `localStorage` only when the
 * user ticks « se souvenir ». Never put in a URL, never logged. On loopback no token is needed.
 */
let token: string | null = readStored(STORAGE_KEY)
let loginRequired = false
const login = createListeners()
const tokenChange = createListeners()

export function getToken(): string | null {
  return token
}

/** `Authorization` header for every `/api` call, empty when no token is known. */
export function authHeaders(): Record<string, string> {
  return token ? { Authorization: `Bearer ${token}` } : {}
}

export function setToken(value: string, remember: boolean): void {
  token = value.trim() === '' ? null : value.trim()
  writeStored(STORAGE_KEY, remember ? token : null)
  loginRequired = false
  login.emit()
  tokenChange.emit()
}

export function clearToken(): void {
  token = null
  writeStored(STORAGE_KEY, null)
  login.emit()
  tokenChange.emit()
}

/** A route answered `401`: the app shows the « Connexion » page. */
export function markUnauthorized(): void {
  if (loginRequired) return
  loginRequired = true
  login.emit()
}

/** Android: the daemon address changed; restart the stream and the cache (the token stays as is). */
export function notifyServerChange(): void {
  loginRequired = false
  login.emit()
  tokenChange.emit()
}

export function isLoginRequired(): boolean {
  return loginRequired || (IS_ANDROID && !hasServerUrl())
}

/** Called when the token changes (login, logout): the stream and the cache restart. */
export const onTokenChange = tokenChange.subscribe

export function useLoginRequired(): boolean {
  return useSyncExternalStore(login.subscribe, isLoginRequired)
}

export function useHasToken(): boolean {
  return useSyncExternalStore(login.subscribe, () => token !== null)
}

/** `fetch` with the token header; a `401` flips the app to the login page. */
export async function authFetch(input: string, init: RequestInit = {}): Promise<Response> {
  const headers = { ...authHeaders(), ...((init.headers as Record<string, string> | undefined) ?? {}) }
  const response = await fetch(input, { ...init, headers })
  if (response.status === 401) markUnauthorized()
  return response
}

/** Single-use `?es=` token for the `EventSource` (`POST /api/events/token`); null when the route is absent. */
export async function fetchEventToken(signal?: AbortSignal): Promise<string | null> {
  const response = await authFetch(`${apiBase()}/events/token`, {
    method: 'POST',
    headers: { Accept: 'application/json' },
    ...(signal ? { signal } : {}),
  })
  if (response.status === 401) throw new Error('unauthorized')
  if (!response.ok) return null
  const body = (await response.json().catch(() => null)) as { token?: unknown } | null
  return typeof body?.token === 'string' ? body.token : null
}
