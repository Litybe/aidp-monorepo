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
            <button
              type="button"
              className="inline-flex h-7 shrink-0 items-center gap-1.5 rounded-sm border border-line-strong bg-raised px-2.5 text-xs font-medium text-ink hover:bg-line"
              onClick={() => {
                dismissToast(toast.id)
                toast.undo?.()
              }}
            >
              <Icon name="undo" size={13} />
              Annuler
              <kbd className="hidden sm:inline">Ctrl Z</kbd>
            </button>
          ) : null}
          <button
            type="button"
            aria-label="Fermer"
            className="inline-flex size-7 shrink-0 items-center justify-center rounded-sm text-ink-faint hover:bg-raised hover:text-ink"
            onClick={() => dismissToast(toast.id)}
          >
            <Icon name="x" size={14} />
          </button>
        </div>
      ))}
    </div>
  )
}
