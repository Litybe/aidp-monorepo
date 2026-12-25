import { Button } from '../../components/ui/Button'
import { useContext, useEffect, useLayoutEffect, useRef, useState, type FormEvent } from 'react'
import { browserClose, browserNavigate, browserOpen, browserResize, DEFAULT_ADDRESS, hasNativeBrowser, normalizeAddress, onBrowserAddress, rectOf } from '../../desk/browser'
import { openExternal } from '../../desk/native'
import { Icon } from '../../components/ui/Icon'
import { isLocalPath, localFileOf, SessionBrowserContext } from '../issue/markdown'

/** Only a web address leaves for a new tab when the shell has no browser of its own. */
const HTTP_URL = /^https?:\/\//i

/** The local file typed or pasted in the address bar (`W:\\out\\page.html`, `file:///…`, quoted by « Copier en tant que chemin »); null for a web address or a search. */
function localAddress(draft: string): string | null {
  const text = draft.trim().replace(/^(["'`])(.*)\1$/, '$2')
  return /^file:\/\//i.test(text) || isLocalPath(text) ? localFileOf(text) : null
}

/** How long the APK overlay keeps following the pane after a layout change: the mobile drawer slides in. */
const FOLLOW_MS = 600

/**
 * Browser tab of the session panel. In Desk a child webview of the window is laid over the box, in the APK an overlay
 * WebView (no `X-Frame-Options` limit); elsewhere an iframe, which many sites refuse, with the external link as the way out.
 */
export function SessionBrowserPane({ target = null }: { target?: { url: string; n: number } | null }) {
  const browser = useContext(SessionBrowserContext)
  const [native] = useState(hasNativeBrowser)
  const [url, setUrl] = useState(target?.url ?? DEFAULT_ADDRESS)
  const [draft, setDraft] = useState(target?.url ?? DEFAULT_ADDRESS)
  const [reloads, setReloads] = useState(0)
  const [seen, setSeen] = useState(target?.n ?? 0)
  if (target && target.n !== seen) {
    setSeen(target.n)
    setUrl(target.url)
    setDraft(target.url)
  }
  const box = useRef<HTMLDivElement>(null)
  // The page the native browser shows: it changes when the user follows links inside it.
  const shown = useRef(url)

  // `seen` too: a link clicked again brings the browser back to it after it wandered elsewhere.
  useLayoutEffect(() => {
    shown.current = url
    const el = box.current
    if (!native || !el) return
    void browserOpen(url, rectOf(el)).catch(() => undefined)
  }, [native, url, seen])

  useEffect(() => {
    const el = box.current
    if (!native || !el) return
    let last = ''
    const follow = () => {
      const rect = rectOf(el)
      const key = `${rect.x},${rect.y},${rect.w},${rect.h}`
      if (key === last) return
      last = key
      void browserResize(rect).catch(() => undefined)
    }
    // A slide moves the box without resizing it: follow it frame by frame for a moment, then stop (no idle loop).
    let frame = 0
    let until = 0
    const step = () => {
      follow()
      frame = performance.now() < until ? requestAnimationFrame(step) : 0
    }
    const burst = () => {
      until = performance.now() + FOLLOW_MS
      if (frame === 0) frame = requestAnimationFrame(step)
    }
    const observer = new ResizeObserver(burst)
    observer.observe(el)
    window.addEventListener('resize', burst)
    document.addEventListener('transitionend', burst, true)
    document.addEventListener('animationend', burst, true)
    burst()
    const off = onBrowserAddress((address) => {
      shown.current = address
      setDraft(address)
    })
    return () => {
      off()
      cancelAnimationFrame(frame)
      observer.disconnect()
      window.removeEventListener('resize', burst)
      document.removeEventListener('transitionend', burst, true)
      document.removeEventListener('animationend', burst, true)
      void browserClose().catch(() => undefined)
    }
  }, [native])

  const go = (event: FormEvent) => {
    event.preventDefault()
    const file = localAddress(draft)
    if (file !== null && browser !== null) return browser.open(file)
    const next = normalizeAddress(draft)
    setDraft(next)
    if (next === shown.current) {
      if (native) void browserNavigate('reload').catch(() => undefined)
      else setReloads((n) => n + 1)
    } else if (next === url) {
      shown.current = next
      void browserNavigate('url', next).catch(() => undefined)
    } else setUrl(next)
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      <form onSubmit={go} className="flex shrink-0 items-center gap-1 border-b border-line p-1.5">
        <Button variant="icon" aria-label="Retour" title="Retour" disabled={!native} onClick={() => void browserNavigate('back').catch(() => undefined)}>
          <Icon name="chevronLeft" size={14} />
        </Button>
        <Button variant="icon" aria-label="Recharger" title="Recharger" onClick={() => (native ? void browserNavigate('reload').catch(() => undefined) : setReloads((n) => n + 1))}>
          <Icon name="refresh" size={14} />
        </Button>
        <input aria-label="Adresse" value={draft} onChange={(event) => setDraft(event.target.value)} spellCheck={false} className="h-7 min-w-0 flex-1 rounded-sm border border-line bg-canvas px-2 text-xs text-ink outline-none focus:border-accent" />
        <Button variant="icon" aria-label="Ouvrir dans le navigateur" title="Ouvrir dans le navigateur" onClick={() => void openExternal(shown.current).then((done) => done || !HTTP_URL.test(shown.current) || window.open(shown.current, '_blank', 'noopener'))}>
          <Icon name="external" size={14} />
        </Button>
      </form>
      <div ref={box} className="min-h-0 flex-1">
        {native ? null : <iframe key={`${url}#${reloads}`} title="Navigateur" src={url} sandbox={url.includes('/api/local-view/') ? 'allow-scripts allow-forms allow-popups' : 'allow-scripts allow-forms allow-popups allow-same-origin'} className="size-full border-0 bg-white" />}
      </div>
      {native ? null : <p className="shrink-0 border-t border-line px-2 py-1 text-[11px] text-ink-faint">Hors AIDP Desk, beaucoup de sites refusent l'affichage intégré : utilisez « Ouvrir dans le navigateur ».</p>}
    </div>
  )
}
