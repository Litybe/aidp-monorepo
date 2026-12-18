import { useContext, useRef, useState } from 'react'
import { downloadAuthUrl, sessionFileUrl } from '../../api/actions'
import { IS_DESK } from '../../api/base'
import { useAuthMediaUrl } from '../../components/useAuthMediaUrl'
import { Icon, type IconName } from '../../components/ui/Icon'
import { openLocalFile, revealInExplorer } from '../../desk/native'
import { OpenLocalFileContext } from '../issue/markdown'

const CARD = 'my-1 flex flex-wrap items-center gap-2 rounded-card border border-line bg-card px-3 py-2 text-xs text-ink'
const BTN = 'rounded-sm border border-line px-2 py-0.5 text-ink-muted hover:text-ink'
const SPEEDS = [1, 1.25, 1.5, 2] as const
const AUDIO_POS_KEY = 'aidp:audio-pos:'

export const baseName = (path: string): string => path.split(/[\\/]/).filter(Boolean).pop() ?? path

function DownloadButton({ sessionId, path }: { sessionId: string; path: string }) {
  return (
    <button type="button" className={BTN} onClick={() => void downloadAuthUrl(sessionFileUrl(sessionId, path, { download: true }), baseName(path))}>
      Télécharger
    </button>
  )
}

/** An audio file of the session: player, speed picker, resumed position and download. */
export function AudioCard({ sessionId, path }: { sessionId: string; path: string }) {
  const src = useAuthMediaUrl(sessionFileUrl(sessionId, path))
  const audio = useRef<HTMLAudioElement>(null)
  const [speed, setSpeed] = useState<number>(1)
  const pick = (value: number) => {
    setSpeed(value)
    if (audio.current) audio.current.playbackRate = value
  }
  return (
    <div className={`${CARD} flex-col items-stretch`}>
      <span className="flex items-center gap-2">
        <Icon name="audio" size={14} />
        <span className="min-w-0 flex-1 truncate" title={path}>{baseName(path)}</span>
        <DownloadButton sessionId={sessionId} path={path} />
      </span>
      {src ? (
        <audio
          ref={audio}
          controls
          preload="metadata"
          src={src}
          className="w-full"
          onLoadedMetadata={(event) => {
            const saved = Number(localStorage.getItem(AUDIO_POS_KEY + path))
            if (saved > 0) event.currentTarget.currentTime = saved
          }}
          onTimeUpdate={(event) => localStorage.setItem(AUDIO_POS_KEY + path, String(event.currentTarget.currentTime))}
        />
      ) : null}
      <span role="group" aria-label="Vitesse" className="flex gap-1">
        {SPEEDS.map((value) => (
          <button key={value} type="button" aria-pressed={speed === value} className={`${BTN} ${speed === value ? 'text-accent' : ''}`} onClick={() => pick(value)}>
            {`${value}×`}
          </button>
        ))}
      </span>
    </div>
  )
}

/** A video file of the session; a format the browser cannot play falls back to open / download. */
export function VideoCard({ sessionId, path }: { sessionId: string; path: string }) {
  const src = useAuthMediaUrl(sessionFileUrl(sessionId, path))
  const [failed, setFailed] = useState(false)
  if (failed) {
    return (
      <div className={CARD}>
        <Icon name="file" size={14} />
        <span className="min-w-0 flex-1 truncate" title={path}>{baseName(path)}</span>
        {IS_DESK ? (
          <button type="button" className={BTN} onClick={() => void openLocalFile(path).catch(() => undefined)}>
            Ouvrir
          </button>
        ) : null}
        <DownloadButton sessionId={sessionId} path={path} />
      </div>
    )
  }
  return src ? <video controls preload="metadata" src={src} className="max-h-96 max-w-full rounded-sm" onError={() => setFailed(true)} /> : null
}

const extensionLabel = (path: string): string => {
  const name = baseName(path)
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ''
}

/** A file or folder cited by the session: preview, reveal in the file manager, download. */
export function FileCard({ sessionId, path, isDir = false }: { sessionId: string; path: string; isDir?: boolean }) {
  const preview = useContext(OpenLocalFileContext)
  const icon: IconName = isDir ? 'file' : 'doc'
  return (
    <div className={CARD}>
      <Icon name={icon} size={14} />
      <span className="min-w-0 flex-1">
        <span className="block truncate">{baseName(path)}</span>
        <span className="block truncate text-ink-faint" title={path}>{isDir ? path : extensionLabel(path) || path}</span>
      </span>
      {!isDir && preview ? (
        <button type="button" className={BTN} onClick={() => preview(path)}>
          Aperçu
        </button>
      ) : null}
      {IS_DESK ? (
        <button type="button" className={BTN} onClick={() => void revealInExplorer(path).catch(() => undefined)}>
          Révéler
        </button>
      ) : null}
      {isDir ? null : <DownloadButton sessionId={sessionId} path={path} />}
    </div>
  )
}
