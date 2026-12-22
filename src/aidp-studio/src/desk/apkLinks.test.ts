import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { browserClose, browserNavigate, browserOpen, browserResize, hasNativeBrowser, onBrowserAddress } from './browser'
import { IN_APP_BROWSER_SCOPE, installApkLinks, openExternal, openWeb, setInAppBrowser } from './native'

type Holder = { AidpLinks?: { open: (url: string) => boolean }; AidpBrowser?: Record<string, (...args: unknown[]) => void>; __aidpBrowser?: (url: string) => void }
const holder = window as unknown as Holder
const realOpen = window.open
const webOpen = vi.fn(() => null)

/** A click on `<a href>` placed inside `parent`; returns whether the WebView would still follow it. */
function click(href: string, parent: HTMLElement = document.body, attrs: Record<string, string> = {}): boolean {
  const link = document.createElement('a')
  link.href = href
  link.setAttribute('href', href)
  for (const [k, v] of Object.entries(attrs)) link.setAttribute(k, v)
  parent.appendChild(link)
  let followed = false
  // Last listener: notes the verdict, then stops jsdom from navigating.
  const verdict = (e: Event) => {
    followed = !e.defaultPrevented
    e.preventDefault()
  }
  window.addEventListener('click', verdict, { once: true })
  link.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, button: 0 }))
  link.remove()
  return followed
}

describe('APK links', () => {
  const open = vi.fn<(url: string) => boolean>(() => true)
  beforeAll(() => {
    vi.stubEnv('MODE', 'android')
    window.open = webOpen
    holder.AidpLinks = { open }
    installApkLinks()
  })
  beforeEach(() => {
    vi.stubEnv('MODE', 'android')
    holder.AidpLinks = { open }
    open.mockClear()
  })
  afterEach(() => {
    vi.unstubAllEnvs()
    document.body.innerHTML = ''
  })

  it('sends external links to the phone browser through the bridge', async () => {
    expect(await openExternal(' https://docs.unity3d.com/x ')).toBe(true)
    expect(await openExternal('//cdn.x/a')).toBe(true)
    expect(await openExternal('mailto:a@b.c')).toBe(true)
    expect(open.mock.calls.map(([u]) => u)).toEqual(['https://docs.unity3d.com/x', 'https://cdn.x/a', 'mailto:a@b.c'])
    expect(await openExternal('file:///c:/x')).toBe(false)
  })

  it('intercepts external anchors, leaves in-app and download links alone', () => {
    expect(click('https://example.com/a')).toBe(false)
    expect(open).toHaveBeenCalledWith('https://example.com/a')
    open.mockClear()
    expect(click('/sessions/1')).toBe(true)
    expect(click('https://example.com/f.zip', document.body, { download: '' })).toBe(true)
    expect(open).not.toHaveBeenCalled()
  })

  it('keeps web links of a session page in its browser tab', async () => {
    const tab = vi.fn()
    const off = setInAppBrowser(tab)
    const page = document.createElement('div')
    page.setAttribute(IN_APP_BROWSER_SCOPE, '')
    document.body.appendChild(page)
    expect(click('https://example.com/in', page)).toBe(false)
    expect(tab).toHaveBeenCalledWith('https://example.com/in')
    expect(click('https://example.com/out')).toBe(false)
    expect(open).toHaveBeenCalledWith('https://example.com/out')
    expect(click('mailto:a@b.c', page)).toBe(false)
    expect(open).toHaveBeenCalledWith('mailto:a@b.c')
    expect(await openWeb('https://example.com/web')).toBe(true)
    expect(tab).toHaveBeenLastCalledWith('https://example.com/web')
    off()
    expect(await openWeb('https://example.com/later')).toBe(true)
    expect(open).toHaveBeenLastCalledWith('https://example.com/later')
  })

  it('falls back to the WebView when the APK has no bridge', () => {
    delete holder.AidpLinks
    expect(click('https://example.com/old')).toBe(false)
    return vi.waitFor(() => expect(webOpen).toHaveBeenCalledWith('https://example.com/old', '_blank', 'noopener'))
  })

  afterAll(() => {
    window.open = realOpen
    delete holder.AidpLinks
  })
})

describe('APK session browser', () => {
  afterEach(() => {
    vi.unstubAllEnvs()
    delete holder.AidpBrowser
  })

  it('drives the overlay WebView with the Desk commands', async () => {
    vi.stubEnv('MODE', 'android')
    expect(hasNativeBrowser()).toBe(false)
    const bridge = { open: vi.fn(), resize: vi.fn(), navigate: vi.fn(), close: vi.fn() }
    holder.AidpBrowser = bridge
    expect(hasNativeBrowser()).toBe(true)
    const rect = { x: 1, y: 2, w: 300, h: 400 }
    await browserOpen('https://a.fr', rect)
    await browserResize(rect)
    await browserNavigate('back')
    await browserNavigate('url', 'https://b.fr')
    await browserClose()
    expect(bridge.open).toHaveBeenCalledWith('https://a.fr', 1, 2, 300, 400)
    expect(bridge.resize).toHaveBeenCalledWith(1, 2, 300, 400)
    expect(bridge.navigate.mock.calls).toEqual([['back', ''], ['url', 'https://b.fr']])
    expect(bridge.close).toHaveBeenCalled()
  })

  it('reports the addresses the overlay reaches', () => {
    vi.stubEnv('MODE', 'android')
    holder.AidpBrowser = { open: vi.fn(), resize: vi.fn(), navigate: vi.fn(), close: vi.fn() }
    const seen = vi.fn()
    const off = onBrowserAddress(seen)
    holder.__aidpBrowser?.('https://c.fr/')
    expect(seen).toHaveBeenCalledWith('https://c.fr/')
    off()
    expect(holder.__aidpBrowser).toBeUndefined()
  })

  it('stays an iframe in the web build', () => {
    holder.AidpBrowser = { open: vi.fn() }
    expect(hasNativeBrowser()).toBe(false)
  })
})
