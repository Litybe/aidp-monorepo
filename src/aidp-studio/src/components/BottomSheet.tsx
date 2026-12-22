import type { ReactNode } from 'react'
import { Button } from './ui/Button'
import { Dialog } from './ui/Dialog'

interface BottomSheetProps {
  title: string
  onClose: () => void
  children: ReactNode
}

/** Phone bottom sheet. */
export function BottomSheet({ title, onClose, children }: BottomSheetProps) {
  return (
    <Dialog
      label={title}
      onClose={onClose}
      placement="bottom"
      className="max-h-[80dvh] overflow-auto rounded-t-2xl border-t border-line-strong bg-card p-3 pb-6 [&_button]:min-h-11 [&_button]:px-3 [&_button]:text-sm [&_input]:min-h-11 [&_select]:min-h-11"
    >
      <div className="mb-3 flex items-center justify-between">
        <h2 className="text-sm font-semibold text-ink">{title}</h2>
        <Button variant="ghost" onClick={onClose}>
          Fermer
        </Button>
      </div>
      {children}
    </Dialog>
  )
}
