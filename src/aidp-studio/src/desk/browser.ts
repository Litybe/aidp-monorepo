import { tauri } from './native'

/** What the address bar accepts: a URL, a bare host (`example.com`), else a Google search. */
export function normalizeAddress(input: string): string {
  const text = input.trim()
  if (/^https?:\/\//i.test(text)) return text
  if (!/\s/.test(text) && /^(localhost|[\w-]+(\.[\w-]+)+)(:\d+)?([/?#].*)?$/i.test(text)) return `https://${text}`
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

export const browserOpen = (url: string, rect: Rect) => invoke('browser_open', { url, ...rect })
export const browserResize = (rect: Rect) => invoke('browser_resize', { ...rect })
export const browserNavigate = (action: 'back' | 'reload' | 'url', url?: string) => invoke('browser_navigate', { action, url })
export const browserClose = () => invoke('browser_close', {})
