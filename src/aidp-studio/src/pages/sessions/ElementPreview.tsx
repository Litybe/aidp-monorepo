import { useContext, useState } from 'react'
import { downloadAuthUrl, sessionFileUrl } from '../../api/actions'
import { IS_DESK } from '../../api/base'
import { ApiError } from '../../api/client'
import { useSessionFileText } from '../../api/f1queries'
import type { SessionElement } from '../../api/generated/SessionElement'
import { AuthImage } from '../../components/AuthImage'
import { Icon } from '../../components/ui/Icon'
import { SBTN_ICON } from '../../components/ui/classes'
import { isApk, openExternal, openLocalFile, openWeb } from '../../desk/native'
import { download } from '../issue/diagramView'
import { Markdown, SessionBrowserContext } from '../issue/markdown'
import { VIEWABLE_FILE } from './localView'

const HTTP_FORBIDDEN = 403
const HTTP_TOO_LARGE = 413
const HTTP_NOT_TEXT = 415
const HTTP_URL = /^https?:\/\//i
const PIXELATED = { imageRendering: 'pixelated' } as const

/** What to tell when the daemon refuses a preview. */
function refusalText(error: unknown): string {
  const status = error instanceof ApiError ? error.status : null
  if (status === HTTP_FORBIDDEN) return 'Fichier hors des dossiers autorisés de la session.'
  if (status === HTTP_TOO_LARGE) return 'Fichier trop volumineux pour l’aperçu.'
  if (status === HTTP_NOT_TEXT) return 'Aperçu indisponible : ce fichier n’est pas du texte.'
  return 'Fichier introuvable.'
}

/** Opens a link in the system browser (Desk), the session's browser tab (APK), or a new tab. */
export function openLink(url: string): void {
  void openWeb(url).then((done) => done || !HTTP_URL.test(url) || window.open(url, '_blank', 'noopener'))
}

const COPIED_MS = 1500
const MD_FILE = /\.(md|markdown)$/i
const HTML_FILE = /\.(html|htm)$/i

/** Copies a text; `copied` stays true for 1.5 s. */
export function useCopy(): { copied: boolean; copy: (text: string) => void } {
  const [copied, setCopied] = useState(false)
  const copy = (text: string) => {
    void navigator.clipboard
      ?.writeText(text)
      .then(() => {
        setCopied(true)
        window.setTimeout(() => setCopied(false), COPIED_MS)
      })
      .catch(() => undefined)
  }
  return { copied, copy }
}

function TextBody({ text, source, html, name }: { text: ReturnType<typeof useSessionFileText>; source: boolean; html: boolean; name: string }) {
  if (text.isPending) return <p className="p-3 text-xs text-ink-faint">Chargement…</p>
  if (text.isError) return <p role="alert" className="p-3 text-xs text-ink-muted">{refusalText(text.error)}</p>
  if (html && !source) return <iframe sandbox="allow-scripts" srcDoc={text.data} title={name} className="size-full min-h-[300px] border-0 bg-white" />
  if (!source) {
    return (
      <div className="p-3 text-sm">
        <Markdown source={text.data} />
      </div>
    )
  }
  return <pre className="m-0 p-3 font-mono text-xs break-words whitespace-pre-wrap text-ink-soft">{text.data}</pre>
}

/** Preview of one file of the session inside the side panel: back, open outside, close. */
export function ElementPreview({ sessionId, element, onClose }: { sessionId: string; element: SessionElement; onClose: () => void }) {
  const isImage = element.kind === 'image'
  const url = sessionFileUrl(sessionId, element.target)
  const text = useSessionFileText(sessionId, element.target, !isImage)
  const isMd = MD_FILE.test(element.name)
  const isHtml = HTML_FILE.test(element.name)
  const [view, setView] = useState<'render' | 'source'>('render')
  const { copied, copy } = useCopy()
  const loaded = !isImage && text.data !== undefined
  const canAct = isImage || loaded
  const browser = useContext(SessionBrowserContext)
  // The file route wants the Bearer token, which no browser sends: the APK opens an HTML or SVG file through its
  // public local view, and has no way out for the others.
  const apkView = isApk() && browser !== null && VIEWABLE_FILE.test(element.target)
  const openOutside = () => {
    if (IS_DESK) void openLocalFile(element.target).catch(() => undefined)
    else if (apkView) void browser.localViewUrl(element.target).then(openExternal, () => undefined)
    else window.open(url, '_blank', 'noopener')
  }
  return (
    <section aria-label={`Aperçu de ${element.name}`} className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 items-center gap-1 border-b border-line px-2 py-1.5">
        <button type="button" className={SBTN_ICON} aria-label="Retour à la vue d’ensemble" title="Retour" onClick={onClose}>
          <Icon name="chevronLeft" size={16} />
        </button>
        <h3 className="m-0 min-w-0 flex-1 truncate text-sm font-medium text-ink" title={element.target}>{element.name}</h3>
        {loaded && (isMd || isHtml) ? (
          <div role="group" aria-label="Affichage" className="flex shrink-0 gap-1">
            {(['render', 'source'] as const).map((id) => (
              <button key={id} type="button" aria-pressed={view === id} className={`rounded-sm border border-line px-1.5 py-0.5 text-xs pointer-coarse:min-h-11 ${view === id ? 'text-accent' : 'text-ink-muted hover:text-ink'}`} onClick={() => setView(id)}>
                {id === 'render' ? (isHtml ? 'Aperçu' : 'Rendu') : 'Source'}
              </button>
            ))}
          </div>
        ) : null}
        {canAct ? (
          <>
            <button type="button" className={SBTN_ICON} aria-label="Copier" title="Copier" onClick={() => copy(isImage ? element.target : (text.data ?? ''))}>
              <Icon name={copied ? 'check' : 'copy'} size={16} />
            </button>
            <button type="button" className={SBTN_ICON} aria-label="Télécharger" title="Télécharger" onClick={() => (isImage ? void downloadAuthUrl(url, element.name) : download(text.data ?? '', element.name))}>
              <Icon name="download" size={16} />
            </button>
          </>
        ) : null}
        {isApk() && !apkView ? null : (
          <button type="button" className={SBTN_ICON} aria-label="Ouvrir à l’extérieur" title="Ouvrir à l’extérieur" onClick={openOutside}>
            <Icon name="external" size={16} />
          </button>
        )}
        <button type="button" className={SBTN_ICON} aria-label="Fermer l’aperçu" title="Fermer" onClick={onClose}>
          <Icon name="x" size={16} />
        </button>
      </header>
      <div className="min-h-0 flex-1 overflow-auto">
        {isImage ? (
          <div className="grid place-items-center p-3">
            <AuthImage src={url} alt={element.name} style={PIXELATED} className="max-h-full max-w-full object-contain" />
          </div>
        ) : (
          <TextBody text={text} source={(!isMd && !isHtml) || view === 'source'} html={isHtml} name={element.name} />
        )}
      </div>
    </section>
  )
}
