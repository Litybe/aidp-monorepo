import { useState } from 'react'
import { Icon, type IconName } from '../../components/ui/Icon'
import { CARD_ACTION, CARD_ACTION_PRIMARY, CARD_BODY, ChatCard } from './ChatCard'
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
const ICONS = { youtube: 'play', spotify: 'audio', x: 'external', instagram: 'image' } as const satisfies Record<Embed['provider'], IconName>
const KINDS: Record<string, string> = { video: 'vidéo', track: 'titre', album: 'album', playlist: 'playlist', episode: 'épisode', status: 'post', p: 'publication', reel: 'reel' }
const SANDBOX = 'allow-scripts allow-same-origin allow-presentation'

const hostOf = (url: string): string => {
  try {
    return new URL(url).hostname.replace(/^www\./, '')
  } catch {
    return url
  }
}

/** A third-party embed: nothing is requested until the user asks for the preview. */
export function EmbedCard({ embed }: { embed: Embed }) {
  const [loaded, setLoaded] = useState(false)
  const name = NAMES[embed.provider]
  const external = embed.provider === 'x' || embed.provider === 'instagram'
  const tall = embed.kind === 'album' || embed.kind === 'playlist'
  const kind = KINDS[embed.kind] ?? embed.kind
  return (
    <ChatCard
      family="web"
      icon={ICONS[embed.provider]}
      title={name}
      hint={embed.url}
      meta={external ? 'Aperçu externe' : `${hostOf(embed.url)} · ${kind}`}
      actions={
        <>
          {external ? null : loaded ? (
            <button type="button" className={CARD_ACTION} onClick={() => setLoaded(false)}>Replier</button>
          ) : (
            <button type="button" className={CARD_ACTION_PRIMARY} onClick={() => setLoaded(true)}>Charger l'aperçu</button>
          )}
          <button type="button" className={CARD_ACTION} onClick={() => openLink(embed.url)}>
            {external ? `Ouvrir sur ${name}` : 'Ouvrir'}
            <Icon name="external" size={12} />
          </button>
        </>
      }
    >
      {loaded && embed.provider === 'youtube' ? (
        <div className={CARD_BODY}>
          <iframe title="Vidéo YouTube" src={`https://www.youtube-nocookie.com/embed/${embed.id}`} sandbox={SANDBOX} loading="lazy" referrerPolicy="no-referrer" allowFullScreen className="block aspect-video w-full border-0" />
        </div>
      ) : null}
      {loaded && embed.provider === 'spotify' ? (
        <div className={CARD_BODY}>
          <iframe title="Lecteur Spotify" src={`https://open.spotify.com/embed/${embed.kind}/${embed.id}`} sandbox={SANDBOX} loading="lazy" referrerPolicy="no-referrer" className={`block w-full border-0 ${tall ? 'h-[352px]' : 'h-[152px]'}`} />
        </div>
      ) : null}
    </ChatCard>
  )
}
