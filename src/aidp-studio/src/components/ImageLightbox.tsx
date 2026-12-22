import { Button } from './ui/Button'
import { type ReactNode, useEffect, useState } from 'react'
import { Icon } from './ui/Icon'

type Zoom = 'fit' | 1 | 2 | 4
const ZOOMS: readonly { value: Zoom; label: string }[] = [
  { value: 'fit', label: 'Adapter' },
  { value: 1, label: '1×' },
  { value: 2, label: '2×' },
  { value: 4, label: '4×' },
]
const BTN = 'rounded-sm border border-line bg-black/70 px-2 py-1 text-xs text-white pointer-coarse:min-h-11'

/** An image full screen: Esc, a click outside or the × button closes it; optional zoom and download. */
export function ImageLightbox({ onClose, onDownload, title, zoomable = true, children }: { onClose: () => void; onDownload?: () => void; title?: string; zoomable?: boolean; children: ReactNode }) {
  const [zoom, setZoom] = useState<Zoom>('fit')
  useEffect(() => {
    const close = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', close)
    return () => window.removeEventListener('keydown', close)
  }, [onClose])
  return (
    <div role="dialog" aria-label="Image en plein écran" className="fixed inset-0 z-50 flex flex-col items-center justify-center bg-black p-6 pt-14" onClick={onClose}>
      <div className="absolute inset-x-4 top-3 flex items-center gap-2" onClick={(event) => event.stopPropagation()}>
        <span className="min-w-0 flex-1 truncate font-mono text-xs text-white/70" title={title}>{title}</span>
        {zoomable ? (
          <div role="group" aria-label="Zoom" className="flex gap-1">
            {ZOOMS.map((item) => (
              <Button variant="bare" key={item.label} aria-pressed={zoom === item.value} className={`${BTN} ${zoom === item.value ? 'border-white' : ''}`} onClick={() => setZoom(item.value)}>
                {item.label}
              </Button>
            ))}
          </div>
        ) : null}
        {onDownload ? (
          <Button variant="bare" aria-label="Télécharger" title="Télécharger" className={BTN} onClick={onDownload}>
            <Icon name="download" size={14} />
          </Button>
        ) : null}
        <Button variant="bare" aria-label="Fermer" title="Fermer" className={`${BTN} text-base leading-none`} onClick={onClose}>
          ×
        </Button>
      </div>
      <div className={`flex min-h-0 min-w-0 flex-1 items-center justify-center ${zoom === 'fit' ? '' : 'max-h-full max-w-full overflow-auto'}`} onClick={zoom === 'fit' ? undefined : (event) => event.stopPropagation()}>
        <div style={zoom === 'fit' ? undefined : { transform: `scale(${zoom})`, transformOrigin: 'top left' }} className={zoom === 'fit' ? 'flex max-h-full max-w-full items-center justify-center' : 'm-auto flex shrink-0 items-center justify-center'}>
          {children}
        </div>
      </div>
    </div>
  )
}
