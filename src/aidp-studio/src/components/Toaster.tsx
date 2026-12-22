import { Button } from './ui/Button'
import { dismissToast, useToasts } from '../lib/toast'
import { Icon } from './ui/Icon'

/** Bottom-right toasts; renders nothing while there is none. */
export function Toaster() {
  const toasts = useToasts()
  if (toasts.length === 0) return null
  return (
    <div className="fixed right-5 bottom-20 z-50 flex flex-col gap-2 md:bottom-5" role="status" aria-live="polite">
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className="relative flex h-11 items-center gap-3 overflow-hidden rounded-card border border-line-strong bg-card pr-2 pl-3.5 text-[13.5px] text-ink shadow-[var(--shadow-popover)]"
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
        </div>
      ))}
    </div>
  )
}
