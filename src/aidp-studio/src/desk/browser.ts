import { IS_DESK } from '../api/base'
import { isApk, tauri } from './native'

/** This machine or the local network, where a dev server speaks plain http. */
const LOCAL_HOST = /^(localhost|(127|10)(\.\d+){3}|192\.168(\.\d+){2}|172\.(1[6-9]|2\d|3[01])(\.\d+){2})(?=[:/?#]|$)/i

/** What the address bar accepts: a URL, a bare host (`example.com`, `localhost:5173`), else a Google search. */
export function normalizeAddress(input: string): string {
  const text = input.trim()
  if (/^https?:\/\//i.test(text)) return text
  if (!/\s/.test(text) && /^(localhost|[\w-]+(\.[\w-]+)+)(:\d+)?([/?#].*)?$/i.test(text)) return `${LOCAL_HOST.test(text) ? 'http' : 'https'}://${text}`
  return `https://www.google.com/search?q=${encodeURIComponent(text)}`
}

export const DEFAULT_ADDRESS = 'https://www.google.com'

export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

/** The rectangle of `el` in window coordinates, as the child webview needs it. */
export const rectOf = (el: Element): Rect => {
  const r = el.getBoundingClientRect()
  return { x: r.left, y: r.top, w: Math.max(1, r.width), h: Math.max(1, r.height) }
}

const invoke = (cmd: string, args: Record<string, unknown>): Promise<void> => tauri()?.core?.invoke<void>(cmd, args) ?? Promise.resolve()

/** The APK's overlay WebView (`AidpBrowser` in `MainActivity.kt`), the same commands as the Desk. Absent from an older APK. */
interface ApkBrowser {
  open(url: string, x: number, y: number, w: number, h: number): void
  resize(x: number, y: number, w: number, h: number): void
  navigate(action: string, url: string): void
  close(): void
}
const apkBrowser = (): ApkBrowser | undefined => (isApk() ? (window as unknown as { AidpBrowser?: ApkBrowser }).AidpBrowser : undefined)

/** A native browser can lie over the page (Desk child webview, APK overlay WebView): no iframe, no `X-Frame-Options` refusal. */
export const hasNativeBrowser = (): boolean => IS_DESK || apkBrowser() !== undefined

/** Runs `apk` on the APK bridge when there is one, else the Desk command. */
const call = (apk: (bridge: ApkBrowser) => void, cmd: string, args: Record<string, unknown>): Promise<void> => {
  const bridge = apkBrowser()
  if (!bridge) return invoke(cmd, args)
  apk(bridge)
  return Promise.resolve()
}

export const browserOpen = (url: string, rect: Rect) => call((b) => b.open(url, rect.x, rect.y, rect.w, rect.h), 'browser_open', { url, ...rect })
export const browserResize = (rect: Rect) => call((b) => b.resize(rect.x, rect.y, rect.w, rect.h), 'browser_resize', { ...rect })
export const browserNavigate = (action: 'back' | 'reload' | 'url', url?: string) => call((b) => b.navigate(action, url ?? ''), 'browser_navigate', { action, url })
export const browserClose = () => call((b) => b.close(), 'browser_close', {})

/** In the APK, `handler` receives each address the overlay WebView reaches; returns the unsubscribe. */
export function onBrowserAddress(handler: (url: string) => void): () => void {
  if (!apkBrowser()) return () => undefined
  const holder = window as unknown as { __aidpBrowser?: (url: string) => void }
  holder.__aidpBrowser = handler
  return () => {
    if (holder.__aidpBrowser === handler) delete holder.__aidpBrowser
  }
}
