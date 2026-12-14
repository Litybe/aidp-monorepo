import { useState } from 'react'
import { CAPTURE_CAP, captureLabel } from '../lib/captures'
import { AuthImage } from './AuthImage'

export interface CaptureItem {
  key: string
  src: string
  path: string
  kind: string
}

const PIXELATED = { imageRendering: 'pixelated' } as const

/** Gameplay captures and GIFs as a grid. */
export function CaptureGrid({ items }: { items: readonly CaptureItem[] }) {
  const [all, setAll] = useState(false)
  const shown = all ? items : items.slice(0, CAPTURE_CAP)
  return (
    <div className="space-y-3">
      <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {shown.map((item) => (
          <li key={item.key} className="min-w-0 overflow-hidden rounded-md border border-line bg-card">
            <div className="grid min-h-11 place-items-center bg-raised p-2">
              <AuthImage src={item.src} alt={`Capture : ${item.path}`} style={PIXELATED} className="max-h-56 max-w-full object-contain" />
            </div>
            <p className="truncate border-t border-line px-2 py-1.5 font-mono text-xs text-ink-soft" title={item.path}>
              {captureLabel(item.path)}
              {item.kind === 'gif' ? <span className="ml-2 text-ink-faint">GIF</span> : null}
            </p>
          </li>
        ))}
      </ul>
      {items.length > shown.length ? (
        <button type="button" className="min-h-11 rounded border border-line px-3 text-sm text-ink-soft hover:bg-raised" onClick={() => setAll(true)}>
          Afficher les {items.length - shown.length} autres captures
        </button>
      ) : null}
    </div>
  )
}
