import { Button } from './ui/Button'
import { type ReactNode, useEffect, useRef } from 'react'

interface BottomSheetProps {
  title: string
  onClose: () => void
  children: ReactNode
}

/** Phone bottom sheet: dim backdrop (no blur), Escape or a tap outside closes, focus moves inside. */
export function BottomSheet({ title, onClose, children }: BottomSheetProps) {
  const panel = useRef<HTMLDivElement>(null)
  const onCloseRef = useRef(onClose)
  useEffect(() => {
    onCloseRef.current = onClose
  })
  useEffect(() => {
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null
    panel.current?.focus()
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onCloseRef.current()
    }
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('keydown', onKey)
      opener?.focus()
    }
  }, [])
  return (
    <div className="fixed inset-0 z-40 flex flex-col justify-end">
      <div aria-hidden="true" className="absolute inset-0 bg-black/60" onClick={onClose} />
      <div
        ref={panel}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
        className="relative max-h-[80dvh] overflow-auto rounded-t-2xl border-t border-line-strong bg-card p-3 pb-6 outline-none [&_button]:min-h-11 [&_button]:px-3 [&_button]:text-sm [&_input]:min-h-11 [&_select]:min-h-11"
      >
        <div className="mb-3 flex items-center justify-between">
          <h2 className="text-sm font-semibold text-ink">{title}</h2>
          <Button variant="bare" className="rounded px-3 text-ink-soft hover:bg-raised" onClick={onClose}>
            Fermer
          </Button>
        </div>
        {children}
      </div>
    </div>
  )
}
