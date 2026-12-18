import { useState } from 'react'
import { sessionFileUrl } from '../../api/actions'
import { AuthImage } from '../../components/AuthImage'
import { ImageLightbox } from '../../components/ImageLightbox'

const PIXELATED = { imageRendering: 'pixelated' } as const

/** An image of the chat: a thumbnail (pixel art stays crisp); a click opens it full screen, Esc or a click closes it. */
export function ChatImage({ sessionId, path }: { sessionId: string; path: string }) {
  const [open, setOpen] = useState(false)
  const src = sessionFileUrl(sessionId, path)
  return (
    <>
      <button type="button" className="block rounded-card border border-line bg-card p-1" title={path} onClick={() => setOpen(true)}>
        <AuthImage src={src} alt={path} style={PIXELATED} className="max-h-64 max-w-64 min-h-16 min-w-16 object-contain" />
      </button>
      {open ? (
        <ImageLightbox onClose={() => setOpen(false)}>
          <AuthImage src={src} alt={path} style={PIXELATED} className="max-h-full max-w-full object-contain" />
        </ImageLightbox>
      ) : null}
    </>
  )
}
