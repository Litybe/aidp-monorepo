import { useContext, useEffect, useRef, useState } from 'react'
import { Icon } from '../../components/ui/Icon'
import { SessionBrowserContext } from '../issue/markdown'
import { CARD_ACTION, CARD_ACTION_PRIMARY, CARD_BODY, ChatCard, folderOf } from './ChatCard'

const MIN_H = 40
const MAX_H = 1200
const DEFAULT_H = 480
const HEIGHT_MESSAGE = 'aidp-local-view-height'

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
  const folder = folderOf(path)
  const kind = /\.svg$/i.test(path) ? 'Image SVG' : 'Page HTML'
  return (
    <ChatCard
      family="file"
      icon="doc"
      title={name}
      hint={path}
      meta={folder ? `${kind} · ${folder}` : kind}
      actions={
        <>
          {url === null ? (
            <button type="button" className={CARD_ACTION_PRIMARY} onClick={show}>Afficher ici</button>
          ) : (
            <button type="button" className={CARD_ACTION} onClick={() => setUrl(null)}>Replier</button>
          )}
          <button type="button" className={CARD_ACTION} aria-label="Ouvrir dans le navigateur" title="Ouvrir dans le navigateur" onClick={() => browser.open(path)}>
            Ouvrir
            <Icon name="external" size={12} />
          </button>
        </>
      }
    >
      {failed ? <p role="alert" className={`${CARD_BODY} m-0 p-2 text-xs text-ink-muted`}>Fichier introuvable ou non autorisé.</p> : null}
      {url === null ? null : (
        <div className={CARD_BODY}>
          <iframe ref={frame} src={url} sandbox="allow-scripts" title={name} style={{ height }} className="block w-full resize-y border-0 bg-white" />
        </div>
      )}
    </ChatCard>
  )
}
