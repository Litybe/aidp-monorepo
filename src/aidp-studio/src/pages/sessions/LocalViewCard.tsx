import { useContext, useEffect, useRef, useState } from 'react'
import { Icon } from '../../components/ui/Icon'
import { SessionBrowserContext } from '../issue/markdown'

const MIN_H = 40
const MAX_H = 1200
const DEFAULT_H = 480
const HEIGHT_MESSAGE = 'aidp-local-view-height'
const BTN = 'rounded-sm border border-line px-1.5 py-0.5 text-xs text-ink-muted hover:text-ink pointer-coarse:min-h-11'

/** A folded card under a message that links a local HTML or SVG file: « Afficher ici » loads its daemon view in a script-only sandbox. */
export function LocalViewCard({ path }: { path: string }) {
  const browser = useContext(SessionBrowserContext)
  const [url, setUrl] = useState<string | null>(null)
  const [failed, setFailed] = useState(false)
  const [height, setHeight] = useState(DEFAULT_H)
  const frame = useRef<HTMLIFrameElement>(null)
  const name = path.split(/[\\/]/).pop() ?? path
  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const data = event.data as { type?: string; h?: number } | null
      if (event.source !== frame.current?.contentWindow || data?.type !== HEIGHT_MESSAGE || typeof data.h !== 'number') return
      setHeight(Math.min(MAX_H, Math.max(MIN_H, data.h)))
    }
    window.addEventListener('message', onMessage)
    return () => window.removeEventListener('message', onMessage)
  }, [])
  if (browser === null) return null
  const show = () => {
    setFailed(false)
    browser.localViewUrl(path).then(setUrl, () => setFailed(true))
  }
  return (
    <div className="my-1 overflow-hidden rounded-card border border-line bg-card">
      <div className="flex items-center gap-1 px-2 py-1">
        <Icon name="doc" size={14} />
        <span className="min-w-0 flex-1 truncate font-mono text-xs text-ink-muted" title={path}>{name}</span>
        {url === null ? (
          <button type="button" className={BTN} onClick={show}>Afficher ici</button>
        ) : (
          <button type="button" className={BTN} onClick={() => setUrl(null)}>Replier</button>
        )}
        <button type="button" className={BTN} onClick={() => browser.open(path)}>Ouvrir dans le navigateur</button>
      </div>
      {failed ? <p role="alert" className="border-t border-line p-2 text-xs text-ink-muted">Fichier introuvable ou non autorisé.</p> : null}
      {url === null ? null : <iframe ref={frame} src={url} sandbox="allow-scripts" title={name} style={{ height }} className="w-full resize-y border-0 border-t border-line bg-white" />}
    </div>
  )
}
