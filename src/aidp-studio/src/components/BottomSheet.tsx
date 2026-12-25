import type { ReactNode } from 'react'
import { Button } from './ui/Button'
import { Dialog } from './ui/Dialog'

interface BottomSheetProps {
  title: string
  headerAction?: ReactNode
  onClose: () => void
  children: ReactNode
}

/** Phone bottom sheet. */
export function BottomSheet({ title, headerAction, onClose, children }: BottomSheetProps) {
  return (
    <Dialog
      label={title}
      onClose={onClose}
      placement="bottom"
      className="max-h-[80dvh] overflow-auto rounded-t-2xl border-t border-line-strong bg-card p-3 pb-6 [&_button]:min-h-11 [&_button]:px-3 [&_button]:text-sm [&_input]:min-h-11 [&_select]:min-h-11"
    >
      <div className="mb-3 flex items-center justify-between gap-2">
        <h2 className="text-sm font-semibold text-ink">{title}</h2>
        <div className="flex items-center gap-1">
          {headerAction}
          <Button variant="ghost" onClick={onClose}>
            Fermer
          </Button>
        </div>
      </div>
      {children}
    </Dialog>
  )
}
