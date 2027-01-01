/** Desk native functions (Tauri shell, `window.__TAURI__`). Everything is a no-op outside the Desk build. */
export interface Channel<T> {
  onmessage: (message: T) => void
}
export interface Tauri {
  core?: {
    invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>
    Channel: new <T>() => Channel<T>
  }
  event?: { listen<T>(name: string, handler: (event: { payload: T }) => void): Promise<() => void> }
  window?: {
    getCurrentWindow(): {
      setTitle(title: string): Promise<void>
      minimize(): Promise<void>
      toggleMaximize(): Promise<void>
      close(): Promise<void>
      isMaximized(): Promise<boolean>
      onResized(handler: () => void): Promise<() => void>
    }
  }
}
/** The one typed access to the shell's global API: the Desk shell, whichever build it loads (embedded `desk` or the daemon's web build). Never the APK, a Tauri shell too. (No import of `api/base`: it uses this.) */
export const tauri = (): Tauri | undefined => (import.meta.env.MODE === 'android' ? undefined : (window as unknown as { __TAURI__?: Tauri }).__TAURI__)

export const nativeAvailable = (): boolean => tauri()?.core !== undefined

/** http(s) (also protocol-relative `//host`) and `mailto:` only: anything else (file:, javascript:) never reaches the system. */
export const isExternalUrl = (href: string): boolean => /^((https?:)?\/\/|mailto:)/i.test(href.trim())

/** The APK (`vite build --mode android`), read at call time so tests can switch it. */
export const isApk = (): boolean => import.meta.env.MODE === 'android'

/** The APK's link bridge (`AidpLinks` in `MainActivity.kt`): the phone's browser. Absent from an older APK. */
const apkLinks = (): { open(url: string): boolean } | undefined => (isApk() ? (window as unknown as { AidpLinks?: { open(url: string): boolean } }).AidpLinks : undefined)

/** Opens `url` in the system browser; false when it is not an external URL or the shell is absent. */
export async function openExternal(url: string): Promise<boolean> {
  if (!isExternalUrl(url)) return false
  const u = url.trim()
  const full = u.startsWith('//') ? `https:${u}` : u
  const links = apkLinks()
  if (links) return links.open(full)
  const core = tauri()?.core
  if (!core) return false
  await core.invoke('plugin:opener|open_url', { url: full })
  return true
}

let inAppBrowser: ((url: string) => void) | null = null

/** Marks the part of the page whose web links open in the in-app browser `setInAppBrowser` registers. */
export const IN_APP_BROWSER_SCOPE = 'data-in-app-browser'

/** Set by a session page in the APK: its http(s) links open in its browser tab. Returns the unregister. */
export function setInAppBrowser(open: (url: string) => void): () => void {
  inAppBrowser = open
  return () => {
    if (inAppBrowser === open) inAppBrowser = null
  }
}

/** A web address from the APK: the session's browser tab when one is registered, else the phone's browser. */
export function openWeb(url: string): Promise<boolean> {
  const u = url.trim()
  if (isApk() && inAppBrowser && /^https?:\/\//i.test(u)) {
    inAppBrowser(u)
    return Promise.resolve(true)
  }
  return openExternal(u)
}

/**
 * Once per page in the APK: its WebView opens no new window, so `target="_blank"` links and `window.open` would
 * replace the app. External links go to the session's browser tab inside an `IN_APP_BROWSER_SCOPE`, else to the
 * phone's browser; an APK without the bridge keeps the old behaviour.
 */
export function installApkLinks(): void {
  if (!isApk()) return
  const open = window.open.bind(window)
  document.addEventListener(
    'click',
    (e) => {
      const link = e.target instanceof Element ? e.target.closest('a[href]') : null
      const href = (link?.getAttribute('href') ?? '').trim()
      if (!link || e.button !== 0 || link.hasAttribute('download') || !isExternalUrl(href)) return
      e.preventDefault()
      const go = link.closest(`[${IN_APP_BROWSER_SCOPE}]`) ? openWeb(href) : openExternal(href)
      void go.then((done) => done || open(href, '_blank', 'noopener'))
    },
    true,
  )
  window.open = (url, ...rest) => {
    if (typeof url === 'string' && isExternalUrl(url) && apkLinks()) {
      void openExternal(url)
      return null
    }
    return open(url, ...rest)
  }
}

/** Opens a document with its default application, shows any other file type in its folder (relative paths and non-files are refused); false outside the Desk. */
export async function openLocalFile(path: string): Promise<boolean> {
  const core = tauri()?.core
  if (!core) return false
  await core.invoke('open_local_file', { path })
  return true
}

/** Shows a file or folder in the system file manager; false outside the Desk. */
export async function revealInExplorer(path: string): Promise<boolean> {
  const core = tauri()?.core
  if (!core) return false
  await core.invoke('reveal_in_explorer', { path })
  return true
}

/** Native folder dialog; null when cancelled or outside the Desk. */
export async function pickFolder(): Promise<string | null> {
  const picked = await tauri()?.core?.invoke<string | string[] | null>('plugin:dialog|open', { options: { directory: true, multiple: false } })
  return (Array.isArray(picked) ? picked[0] : picked) ?? null
}

/** New Desk window on an in-app route such as `/terminals?attach=…`. */
export async function openInNewWindow(route: string): Promise<void> {
  await tauri()?.core?.invoke('open_window', { route })
}

/** The Desk window's own controls (the OS title bar is hidden); undefined outside the Desk. */
export const deskWindow = () => tauri()?.window?.getCurrentWindow()

export interface DeskWindowInfo {
  label: string
  title: string
}

/** The other Desk windows; empty outside the Desk. */
export async function listDeskWindows(): Promise<DeskWindowInfo[]> {
  return (await tauri()?.core?.invoke<DeskWindowInfo[]>('list_desk_windows')) ?? []
}

/** Moves a tab into another Desk window, which opens it and takes focus. */
export async function transferTab(targetLabel: string, path: string, title: string): Promise<void> {
  await tauri()?.core?.invoke('transfer_tab', { targetLabel, path, title })
}

/** A tab dropped at the cursor: into the Desk window under it, else a new window there. Resolves to the receiving window label ('' for a new one, '-' when the tab stays). `trusted`: the page saw the drag leave the bar; `solo`: the window's only tab. */
export async function dropTabAtCursor(path: string, title: string, trusted: boolean, solo: boolean): Promise<string> {
  return (await tauri()?.core?.invoke<string>('drop_tab_at_cursor', { path, title, trusted, solo })) ?? ''
}

/** A tab drag starts: the shell tells the Desk window under the cursor to show a ghost tab. */
export async function tabDragStart(title: string): Promise<void> {
  await tauri()?.core?.invoke('tab_drag_start', { title })
}

/** The tab drag is over: the shell stops watching the cursor. */
export async function tabDragEnd(): Promise<void> {
  await tauri()?.core?.invoke('tab_drag_end')
}

/** Calls `handler` when a tab dragged from another window enters (`active`) or leaves this one; returns the unsubscribe. */
export async function onTabDragHover(handler: (hover: { active: boolean; title: string }) => void): Promise<() => void> {
  const off = await tauri()?.event?.listen<{ active: boolean; title: string }>('aidp://tab-drag-hover', (event) => handler(event.payload))
  return off ?? (() => undefined)
}

/** Calls `handler` for each tab another window moves here; returns the unsubscribe. */
export async function onTabAttach(handler: (tab: { path: string; title: string }) => void): Promise<() => void> {
  const off = await tauri()?.event?.listen<{ path: string; title: string }>('aidp://tab-attach', (event) => handler(event.payload))
  return off ?? (() => undefined)
}

export function setWindowTitle(title: string): void {
  void tauri()?.window?.getCurrentWindow().setTitle(title).catch(() => undefined)
}

/** Native OS notification via `tauri-plugin-notification`; no-op outside the Desk build. */
export async function sendDeskNotification(title: string, body: string): Promise<void> {
  await tauri()?.core?.invoke('plugin:notification|notify', { options: { title, body } })
}

/** A path with spaces is quoted so it stays one word in a prompt. */
export const quotePath = (path: string): string => (/\s/.test(path) ? `"${path}"` : path)

/** Dropped files, as paths, reach the page as a `desk-drop` event (the composer inserts them). */
export const DROP_EVENT = 'desk-drop'

/** Keys that would reload the page or open the webview tools; ignored in the release build. */
export const isReloadKey = (e: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'shiftKey'>): boolean => {
  const k = e.key.toLowerCase()
  return k === 'f5' || k === 'f12' || ((e.ctrlKey || e.metaKey) && (k === 'r' || (e.shiftKey && k === 'i')))
}

/** Marks a link the session page opens itself in its browser tab on a plain click (Ctrl/Cmd+click still goes to the system). */
export const SESSION_BROWSER_LINK = 'data-session-browser'

/** Once per page: external links, file drops, no reload and no native webview menu in release, and fresh terminals. */
export function installDeskNative(): void {
  const t = tauri()
  if (!t?.core) return
  // Shells left by the page this one replaced (a reload) are not reattached: drop them.
  void t.core.invoke('term_close_all').catch(() => undefined)
  document.addEventListener(
    'click',
    (e) => {
      const link = e.target instanceof Element ? e.target.closest('a[href]') : null
      const href = (link?.getAttribute('href') ?? '').trim()
      if (!link || !isExternalUrl(href)) return
      if (link.hasAttribute(SESSION_BROWSER_LINK) && e.button === 0 && !e.ctrlKey && !e.metaKey) return
      e.preventDefault()
      void openExternal(href)
    },
    true,
  )
  const open = window.open.bind(window)
  window.open = (url, ...rest) => {
    if (typeof url === 'string' && isExternalUrl(url)) {
      void openExternal(url)
      return null
    }
    return open(url, ...rest)
  }
  void t.event?.listen<{ paths: string[] }>('tauri://drag-drop', (e) => {
    if (e.payload.paths.length > 0) window.dispatchEvent(new CustomEvent(DROP_EVENT, { detail: e.payload.paths }))
  })
  if (import.meta.env.PROD) {
    window.addEventListener('keydown', (e) => isReloadKey(e) && e.preventDefault(), true)
    // After Studio's own menu (document level), which prevents the default itself.
    window.addEventListener('contextmenu', (e) => e.preventDefault())
  }
}
