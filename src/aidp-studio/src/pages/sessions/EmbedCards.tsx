import { useState } from 'react'
import { openLink } from './ElementPreview'

export type Embed = { provider: 'youtube' | 'spotify' | 'x' | 'instagram'; id: string; kind: string; url: string }

const YT_WATCH = /^https?:\/\/(?:www\.|m\.)?youtube\.com\/watch\?(?:[^#\s]*&)?v=([\w-]{6,})/i
const YT_SHORT = /^https?:\/\/(?:youtu\.be\/|(?:www\.)?youtube\.com\/shorts\/)([\w-]{6,})/i
const SPOTIFY = /^https?:\/\/open\.spotify\.com\/(track|album|playlist|episode)\/(\w+)/i
const X_STATUS = /^https?:\/\/(?:www\.)?(?:x|twitter)\.com\/\w+\/status\/(\d+)/i
const INSTAGRAM = /^https?:\/\/(?:www\.)?instagram\.com\/(p|reel)\/([\w-]+)/i

/** The embeddable service a bare URL points at, or null. */
export function parseEmbedUrl(url: string): Embed | null {
  const u = url.trim()
  const yt = YT_WATCH.exec(u) ?? YT_SHORT.exec(u)
  if (yt) return { provider: 'youtube', id: yt[1] ?? '', kind: 'video', url: u }
  const sp = SPOTIFY.exec(u)
  if (sp) return { provider: 'spotify', id: sp[2] ?? '', kind: sp[1] ?? '', url: u }
  const x = X_STATUS.exec(u)
  if (x) return { provider: 'x', id: x[1] ?? '', kind: 'status', url: u }
  const ig = INSTAGRAM.exec(u)
  if (ig) return { provider: 'instagram', id: ig[2] ?? '', kind: ig[1] ?? '', url: u }
  return null
}

const NAMES = { youtube: 'YouTube', spotify: 'Spotify', x: 'X', instagram: 'Instagram' } as const
const BTN = 'rounded-sm border border-line px-2 py-0.5 text-xs text-ink-muted hover:text-ink pointer-coarse:min-h-11'
const SANDBOX = 'allow-scripts allow-same-origin allow-presentation'

/** A third-party embed: nothing is requested until the user asks for the preview. */
export function EmbedCard({ embed }: { embed: Embed }) {
  const [loaded, setLoaded] = useState(false)
  const name = NAMES[embed.provider]
  const external = embed.provider === 'x' || embed.provider === 'instagram'
  const tall = embed.kind === 'album' || embed.kind === 'playlist'
  if (loaded && embed.provider === 'youtube') {
    return <iframe title="Vidéo YouTube" src={`https://www.youtube-nocookie.com/embed/${embed.id}`} sandbox={SANDBOX} loading="lazy" referrerPolicy="no-referrer" allowFullScreen className="my-2 block aspect-video w-full max-w-xl rounded-card border-0" />
  }
  if (loaded && embed.provider === 'spotify') {
    return <iframe title="Lecteur Spotify" src={`https://open.spotify.com/embed/${embed.kind}/${embed.id}`} sandbox={SANDBOX} loading="lazy" referrerPolicy="no-referrer" className={`my-2 block w-full max-w-xl rounded-card border-0 ${tall ? 'h-[352px]' : 'h-[152px]'}`} />
  }
  return (
    <div className="my-2 flex max-w-xl flex-col gap-1 rounded-card border border-line bg-card p-3 text-sm">
      <span className="font-medium text-ink">{name}</span>
      <span className="truncate text-xs text-ink-muted" title={embed.url}>{embed.url}</span>
      {external ? <span className="text-xs text-ink-faint">Aperçu externe</span> : null}
      <div className="mt-1 flex gap-2">
        {external ? null : <button type="button" className={BTN} onClick={() => setLoaded(true)}>Charger l'aperçu</button>}
        <button type="button" className={BTN} onClick={() => openLink(embed.url)}>{external ? `Ouvrir sur ${name}` : 'Ouvrir'}</button>
      </div>
    </div>
  )
}
