import { Button } from './ui/Button'
import { useRef } from 'react'
import { leaveToast } from '../lib/motion'
import { dismissToast, TOAST_MS, useToasts } from '../lib/toast'
import { Flip } from './ui/Flip'
import { Icon } from './ui/Icon'

/** Bottom-right toasts; renders nothing while there is none. */
export function Toaster() {
  const toasts = useToasts()
  const root = useRef<HTMLDivElement>(null)
  if (toasts.length === 0) return null
  return (
    <div ref={root} className="fixed right-5 bottom-20 z-50 flex flex-col gap-2 md:bottom-5" role="status" aria-live="polite">
      <Flip root={root} watch={toasts} />
      {toasts.map((toast) => (
        <div
          key={toast.id}
          ref={leaveToast}
          data-flip={toast.id}
          className="anim-toast relative flex h-11 items-center gap-3 overflow-hidden rounded-card border border-line-strong bg-card pr-2 pl-3.5 text-[13.5px] text-ink shadow-[var(--shadow-popover)]"
        >
          <Icon name="check" size={14} className="text-ok" />
          <span className="min-w-0 truncate">{toast.text}</span>
          {toast.undo ? (
            <Button
              size="sm" className="shrink-0 gap-1.5"
              onClick={() => {
                dismissToast(toast.id)
                toast.undo?.()
              }}
            >
              <Icon name="undo" size={13} />
              Annuler
              <kbd className="hidden sm:inline">Ctrl Z</kbd>
            </Button>
          ) : null}
          <Button
            aria-label="Fermer"
            variant="icon"
            onClick={() => dismissToast(toast.id)}
          >
            <Icon name="x" size={14} />
          </Button>
          <span aria-hidden="true" className="anim-countdown absolute inset-x-0 bottom-0 h-0.5 bg-accent motion-reduce:hidden" style={{ animationDuration: `${TOAST_MS}ms` }} />
        </div>
      ))}
    </div>
  )
}
