import { type ReactNode, useEffect } from 'react'

/** An image full screen: Esc, a click outside or the × button closes it. */
export function ImageLightbox({ onClose, children }: { onClose: () => void; children: ReactNode }) {
  useEffect(() => {
    const close = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', close)
    return () => window.removeEventListener('keydown', close)
  }, [onClose])
  return (
    <div role="dialog" aria-label="Image en plein écran" className="fixed inset-0 z-50 flex items-center justify-center bg-black p-6" onClick={onClose}>
      <button type="button" aria-label="Fermer" className="absolute right-4 top-4 rounded-full bg-black/70 px-3 py-1 text-xl text-white" onClick={onClose}>
        ×
      </button>
      {children}
    </div>
  )
}
