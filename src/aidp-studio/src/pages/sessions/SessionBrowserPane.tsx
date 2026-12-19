import { useEffect, useLayoutEffect, useRef, useState, type FormEvent } from 'react'
import { IS_DESK } from '../../api/base'
import { browserClose, browserNavigate, browserOpen, browserResize, DEFAULT_ADDRESS, normalizeAddress, rectOf } from '../../desk/browser'
import { openExternal } from '../../desk/native'
import { Icon } from '../../components/ui/Icon'
import { SBTN_ICON } from '../../components/ui/classes'

/**
 * Browser tab of the session panel. In Desk a child webview of the window is laid over the box (no `X-Frame-Options`
 * limit); elsewhere an iframe, which many sites refuse, with the external link as the way out.
 */
export function SessionBrowserPane({ target = null }: { target?: { url: string; n: number } | null }) {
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
  const urlRef = useRef(url)

  useLayoutEffect(() => {
    urlRef.current = url
    const el = box.current
    if (!IS_DESK || !el) return
    void browserOpen(url, rectOf(el)).catch(() => undefined)
  }, [url])

  useEffect(() => {
    const el = box.current
    if (!IS_DESK || !el) return
    const follow = () => void browserResize(rectOf(el)).catch(() => undefined)
    const observer = new ResizeObserver(follow)
    observer.observe(el)
    window.addEventListener('resize', follow)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', follow)
      void browserClose().catch(() => undefined)
    }
  }, [])

  const go = (event: FormEvent) => {
    event.preventDefault()
    const next = normalizeAddress(draft)
    setDraft(next)
    if (next === url) {
      if (IS_DESK) void browserNavigate('reload').catch(() => undefined)
      else setReloads((n) => n + 1)
    } else setUrl(next)
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      <form onSubmit={go} className="flex shrink-0 items-center gap-1 border-b border-line p-1.5">
        <button type="button" className={SBTN_ICON} aria-label="Retour" title="Retour" disabled={!IS_DESK} onClick={() => void browserNavigate('back').catch(() => undefined)}>
          <Icon name="chevronLeft" size={14} />
        </button>
        <button type="button" className={SBTN_ICON} aria-label="Recharger" title="Recharger" onClick={() => (IS_DESK ? void browserNavigate('reload').catch(() => undefined) : setReloads((n) => n + 1))}>
          <Icon name="refresh" size={14} />
        </button>
        <input aria-label="Adresse" value={draft} onChange={(event) => setDraft(event.target.value)} spellCheck={false} className="h-7 min-w-0 flex-1 rounded-sm border border-line bg-canvas px-2 text-xs text-ink outline-none focus:border-accent" />
        <button type="button" className={SBTN_ICON} aria-label="Ouvrir dans le navigateur" title="Ouvrir dans le navigateur" onClick={() => void openExternal(url).then((done) => done || window.open(url, '_blank', 'noopener'))}>
          <Icon name="external" size={14} />
        </button>
      </form>
      <div ref={box} className="min-h-0 flex-1">
        {IS_DESK ? null : <iframe key={`${url}#${reloads}`} title="Navigateur" src={url} sandbox={url.includes('/api/local-view/') ? 'allow-scripts allow-forms allow-popups' : 'allow-scripts allow-forms allow-popups allow-same-origin'} className="size-full border-0 bg-white" />}
      </div>
      {IS_DESK ? null : <p className="shrink-0 border-t border-line px-2 py-1 text-[11px] text-ink-faint">Hors AIDP Desk, beaucoup de sites refusent l'affichage intégré : utilisez « Ouvrir dans le navigateur ».</p>}
    </div>
  )
}
