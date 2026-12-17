import { sessionFileUrl } from '../../api/actions'
import { IS_DESK } from '../../api/base'
import { ApiError } from '../../api/client'
import { useSessionFileText } from '../../api/f1queries'
import type { SessionElement } from '../../api/generated/SessionElement'
import { AuthImage } from '../../components/AuthImage'
import { Icon } from '../../components/ui/Icon'
import { SBTN_ICON } from '../../components/ui/classes'
import { openExternal, openLocalFile } from '../../desk/native'
import { Markdown } from '../issue/markdown'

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

/** Opens a link in the system browser (Desk) or a new tab. */
export function openLink(url: string): void {
  void openExternal(url).then((done) => done || !HTTP_URL.test(url) || window.open(url, '_blank', 'noopener'))
}

function TextBody({ sessionId, element }: { sessionId: string; element: SessionElement }) {
  const text = useSessionFileText(sessionId, element.target, true)
  if (text.isPending) return <p className="p-3 text-xs text-ink-faint">Chargement…</p>
  if (text.isError) return <p role="alert" className="p-3 text-xs text-ink-muted">{refusalText(text.error)}</p>
  if (/\.(md|markdown)$/i.test(element.name)) {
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
  return (
    <section aria-label={`Aperçu de ${element.name}`} className="flex h-full min-h-0 flex-col">
      <header className="flex shrink-0 items-center gap-1 border-b border-line px-2 py-1.5">
        <button type="button" className={SBTN_ICON} aria-label="Retour à la vue d’ensemble" title="Retour" onClick={onClose}>
          <Icon name="chevronLeft" size={16} />
        </button>
        <h3 className="m-0 min-w-0 flex-1 truncate text-sm font-medium text-ink" title={element.target}>{element.name}</h3>
        <button
          type="button"
          className={SBTN_ICON}
          aria-label="Ouvrir à l’extérieur"
          title="Ouvrir à l’extérieur"
          onClick={() => (IS_DESK ? void openLocalFile(element.target).catch(() => undefined) : window.open(url, '_blank', 'noopener'))}
        >
          <Icon name="external" size={16} />
        </button>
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
          <TextBody sessionId={sessionId} element={element} />
        )}
      </div>
    </section>
  )
}
