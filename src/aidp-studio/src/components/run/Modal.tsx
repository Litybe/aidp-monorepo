import type { ReactNode } from 'react'
import { Dialog } from '../ui/Dialog'

interface ModalProps {
  title: string
  onClose: () => void
  children: ReactNode
}

/** A titled dialog at the top of the page. */
export function Modal({ title, onClose, children }: ModalProps) {
  return (
    <Dialog
      label={title}
      onClose={onClose}
      className="mt-6 max-h-[calc(100dvh-3rem)] w-full max-w-md space-y-3 overflow-y-auto overscroll-contain rounded-card border border-line-strong bg-panel p-4 text-sm text-ink shadow-[var(--shadow-popover)]"
    >
      <h2 className="text-[17px] font-semibold text-ink">{title}</h2>
      {children}
    </Dialog>
  )
}
