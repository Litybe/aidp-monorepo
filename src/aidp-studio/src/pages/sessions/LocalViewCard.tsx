import { Button } from '../../components/ui/Button'
import { useContext, useEffect, useRef, useState } from 'react'
import { Icon } from '../../components/ui/Icon'
import { OpenLocalFileContext, SessionBrowserContext } from '../issue/markdown'
import { CARD_BODY, ChatCard, folderOf } from './ChatCard'
import { CHAT_INSERT_EVENT, localViewUrl, withoutSuffix } from './localView'

const MIN_H = 40
const MAX_H = 1200
const DEFAULT_H = 480
const HEIGHT_MESSAGE = 'aidp-local-view-height'
const SEND_MESSAGE = 'aidp-local-view-send'

/**
 * A local HTML or SVG file in a script-only sandbox, through its daemon view: a `srcdoc` frame would inherit the
 * Studio's CSP, which blocks the page's own scripts. As high as the page, or as its box with `fill`.
 */
export function LocalViewFrame({ path, fill = false }: { path: string; fill?: boolean }) {
  const load = useContext(SessionBrowserContext)?.localViewUrl ?? localViewUrl
  const [view, setView] = useState<{ path: string; url: string | null } | null>(null)
  const [height, setHeight] = useState(DEFAULT_H)
  const frame = useRef<HTMLIFrameElement>(null)
  useEffect(() => {
    let live = true
    const show = (url: string | null) => live && setView({ path, url })
    load(path).then(show, () => show(null))
    return () => {
      live = false
    }
  }, [load, path])
  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const data = event.data as { type?: string; h?: number; prompt?: string } | null
      if (event.source !== frame.current?.contentWindow) return
      if (data?.type === HEIGHT_MESSAGE && typeof data.h === 'number') setHeight(Math.min(MAX_H, Math.max(MIN_H, data.h)))
      else if (data?.type === SEND_MESSAGE && typeof data.prompt === 'string') window.dispatchEvent(new CustomEvent(CHAT_INSERT_EVENT, { detail: { text: data.prompt, fenced: false } }))
    }
    window.addEventListener('message', onMessage)
    return () => window.removeEventListener('message', onMessage)
  }, [])
  if (view?.path !== path) return <p className="m-0 p-3 text-xs text-ink-faint">Chargement…</p>
  if (view.url === null) return <p role="alert" className="m-0 p-3 text-xs text-ink-muted">Fichier introuvable ou non autorisé.</p>
  return <iframe ref={frame} src={view.url} sandbox="allow-scripts" title={path.split(/[\\/]/).pop() ?? path} {...(fill ? {} : { style: { height } })} className={`block w-full border-0 bg-white ${fill ? 'h-full min-h-[300px]' : 'resize-y'}`} />
}

/** The card of a local HTML or SVG file: « Afficher ici » loads it under the message; its source and the browser tab are one click away. */
export function LocalViewCard({ path, initiallyOpen = false }: { path: string; initiallyOpen?: boolean }) {
  const browser = useContext(SessionBrowserContext)
  const preview = useContext(OpenLocalFileContext)
  const [open, setOpen] = useState(initiallyOpen)
  if (browser === null) return null
  const file = withoutSuffix(path)
  const folder = folderOf(file)
  const kind = /\.svg$/i.test(file) ? 'Image SVG' : 'Page HTML'
  return (
    <ChatCard
      family="file"
      icon="doc"
      title={path.slice(folder.length).replace(/^[\\/]+/, '')}
      hint={path}
      meta={folder ? `${kind} · ${folder}` : kind}
      actions={
        <>
          <Button variant={open ? 'secondary' : 'soft'} size="sm" aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? 'Replier' : 'Afficher ici'}
          </Button>
          <Button size="sm" aria-label="Ouvrir dans le navigateur" title="Ouvrir dans le navigateur" onClick={() => browser.open(path)}>
            Ouvrir
            <Icon name="external" size={12} />
          </Button>
        </>
      }
      tools={
        preview ? (
          <Button variant="icon" className="size-8" aria-label="Voir dans le panneau" title="Voir dans le panneau (aperçu et source)" onClick={() => preview(file)}>
            <Icon name="code" size={16} />
          </Button>
        ) : null
      }
    >
      {open ? (
        <div className={CARD_BODY}>
          <LocalViewFrame path={path} />
        </div>
      ) : null}
    </ChatCard>
  )
}
