import { useEffect, useState } from 'react'
import { sessionFileUrl } from '../../api/actions'
import { AuthImage } from '../../components/AuthImage'

const PIXELATED = { imageRendering: 'pixelated' } as const

/** An image of the chat: a thumbnail (pixel art stays crisp); a click opens it full screen, Esc or a click closes it. */
export function ChatImage({ sessionId, path }: { sessionId: string; path: string }) {
  const [open, setOpen] = useState(false)
  const src = sessionFileUrl(sessionId, path)
  useEffect(() => {
    if (!open) return
    const close = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setOpen(false)
    }
    window.addEventListener('keydown', close)
    return () => window.removeEventListener('keydown', close)
  }, [open])
  return (
    <>
      <button type="button" className="block rounded-card border border-line bg-card p-1" title={path} onClick={() => setOpen(true)}>
        <AuthImage src={src} alt={path} style={PIXELATED} className="max-h-64 max-w-64 min-h-16 min-w-16 object-contain" />
      </button>
      {open ? (
        <div role="dialog" aria-label="Image en plein écran" className="fixed inset-0 z-50 flex items-center justify-center bg-black p-6" onClick={() => setOpen(false)}>
          <button type="button" aria-label="Fermer" className="absolute right-4 top-4 rounded-full bg-black/70 px-3 py-1 text-xl text-white" onClick={() => setOpen(false)}>
            ×
          </button>
          <AuthImage src={src} alt={path} style={PIXELATED} className="max-h-full max-w-full object-contain" />
        </div>
      ) : null}
    </>
  )
}
