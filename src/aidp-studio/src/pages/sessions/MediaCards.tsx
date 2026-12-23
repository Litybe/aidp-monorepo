import { Button } from '../../components/ui/Button'
import { useContext, useRef, useState } from 'react'
import { downloadAuthUrl, sessionFileUrl } from '../../api/actions'
import { IS_DESK } from '../../api/base'
import { useAuthMediaUrl } from '../../components/useAuthMediaUrl'
import { Icon } from '../../components/ui/Icon'
import { openLocalFile, revealInExplorer } from '../../desk/native'
import { OpenLocalFileContext } from '../issue/markdown'
import { CARD_BODY, ChatCard, folderOf } from './ChatCard'
import { readStored, writeStored } from '../../lib/storage'

const SPEEDS = [1, 1.25, 1.5, 2] as const
const AUDIO_POS_KEY = 'aidp:audio-pos:'
/** One speed of the audio player: four equal segments. */
const SPEED =
  'min-h-9 border-l border-line-strong text-xs text-ink-muted transition-colors duration-120 first:border-l-0 hover:bg-raised hover:text-ink aria-pressed:bg-accent-soft aria-pressed:font-medium aria-pressed:text-accent pointer-coarse:min-h-11!'

export const baseName = (path: string): string => path.split(/[\\/]/).filter(Boolean).pop() ?? path

const extensionLabel = (path: string): string => {
  const name = baseName(path)
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ''
}

/** `Audio · mp3`, or the kind alone when the name has no extension. */
const kindMeta = (kind: string, path: string): string => {
  const ext = extensionLabel(path)
  return ext ? `${kind} · ${ext}` : kind
}

function DownloadButton({ sessionId, path }: { sessionId: string; path: string }) {
  return (
    <Button variant="icon" className="size-8" aria-label="Télécharger" title="Télécharger" onClick={() => void downloadAuthUrl(sessionFileUrl(sessionId, path, { download: true }), baseName(path))}>
      <Icon name="download" size={16} />
    </Button>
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
    <ChatCard family="media" icon="audio" title={baseName(path)} hint={path} meta={kindMeta('Audio', path)} tools={<DownloadButton sessionId={sessionId} path={path} />}>
      <div className={`${CARD_BODY} space-y-2 p-2.5`}>
        {src ? (
          <audio
            ref={audio}
            controls
            preload="metadata"
            src={src}
            className="block w-full"
            onLoadedMetadata={(event) => {
              const saved = Number(readStored(AUDIO_POS_KEY + path))
              if (saved > 0) event.currentTarget.currentTime = saved
            }}
            onTimeUpdate={(event) => writeStored(AUDIO_POS_KEY + path, String(event.currentTarget.currentTime))}
          />
        ) : null}
        <div role="group" aria-label="Vitesse" className="grid max-w-sm grid-cols-4 overflow-hidden rounded-sm border border-line-strong">
          {SPEEDS.map((value) => (
            <Button variant="bare" key={value} aria-pressed={speed === value} className={SPEED} onClick={() => pick(value)}>
              {`${value}×`}
            </Button>
          ))}
        </div>
      </div>
    </ChatCard>
  )
}

/** A video file of the session; a format the browser cannot play falls back to open / download. */
export function VideoCard({ sessionId, path }: { sessionId: string; path: string }) {
  const src = useAuthMediaUrl(sessionFileUrl(sessionId, path))
  const [failed, setFailed] = useState(false)
  const open = IS_DESK ? (
    <Button size="sm" onClick={() => void openLocalFile(path).catch(() => undefined)}>
      Ouvrir
    </Button>
  ) : null
  return (
    <ChatCard
      family="media"
      icon="play"
      title={baseName(path)}
      hint={path}
      meta={failed ? `${kindMeta('Vidéo', path)} · lecture impossible ici` : kindMeta('Vidéo', path)}
      actions={failed ? open : null}
      tools={<DownloadButton sessionId={sessionId} path={path} />}
    >
      {src && !failed ? (
        <div className={`${CARD_BODY} bg-canvas`}>
          <video controls preload="metadata" src={src} className="mx-auto block max-h-96 max-w-full" onError={() => setFailed(true)} />
        </div>
      ) : null}
    </ChatCard>
  )
}

/** A file or folder cited by the session: preview, reveal in the file manager, download. */
export function FileCard({ sessionId, path, isDir = false }: { sessionId: string; path: string; isDir?: boolean }) {
  const preview = useContext(OpenLocalFileContext)
  const folder = folderOf(path.replace(/[\\/]+$/, ''))
  const ext = extensionLabel(path)
  const kind = isDir ? 'Dossier' : ext ? ext.toUpperCase() : 'Fichier'
  const actions = (
    <>
      {!isDir && preview ? (
        <Button variant="soft" size="sm" onClick={() => preview(path)}>
          Aperçu
        </Button>
      ) : null}
      {IS_DESK ? (
        <Button size="sm" onClick={() => void revealInExplorer(path).catch(() => undefined)}>
          Révéler
        </Button>
      ) : null}
    </>
  )
  return (
    <ChatCard
      family="file"
      icon={isDir ? 'file' : 'doc'}
      title={baseName(path)}
      hint={path}
      meta={folder ? `${kind} · ${folder}` : kind}
      actions={(!isDir && preview) || IS_DESK ? actions : null}
      tools={isDir ? null : <DownloadButton sessionId={sessionId} path={path} />}
    />
  )
}
