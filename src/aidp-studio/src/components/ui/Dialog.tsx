import { Dialog as DialogPrimitive } from '@base-ui/react/dialog'
import type { ReactNode } from 'react'
import { leaveDialog, leaveDrawer, leaveFade, leaveSheet } from '../../lib/motion'

const PLACEMENT = {
  top: 'items-start justify-center p-3 pt-[max(0.75rem,env(safe-area-inset-top))]',
  bottom: 'flex-col justify-end',
  right: 'justify-end',
  full: '',
}

const MOTION = {
  top: ['anim-dialog', leaveDialog],
  bottom: ['anim-sheet', leaveSheet],
  right: ['anim-drawer', leaveDrawer],
  full: ['anim-fade', leaveFade],
} as const

interface DialogProps {
  /** Accessible name. */
  label: string
  onClose: () => void
  placement?: keyof typeof PLACEMENT
  className: string
  children: ReactNode
}

/** Shell of every modal surface, mounted while open: focus stays inside, Escape or a press outside closes, focus goes back to the opener. */
export function Dialog({ label, onClose, placement = 'top', className, children }: DialogProps) {
  const [enter, leave] = MOTION[placement]
  return (
    <DialogPrimitive.Root open onOpenChange={(open) => { if (!open) onClose() }}>
      <DialogPrimitive.Portal>
        <DialogPrimitive.Backdrop ref={leaveFade} className="anim-fade fixed inset-0 z-40 bg-[var(--color-scrim)]" />
        <DialogPrimitive.Viewport className={`fixed inset-0 z-40 flex ${PLACEMENT[placement]}`}>
          <DialogPrimitive.Popup ref={leave} aria-label={label} className={`${enter} outline-none ${className}`}>
            {children}
          </DialogPrimitive.Popup>
        </DialogPrimitive.Viewport>
      </DialogPrimitive.Portal>
    </DialogPrimitive.Root>
  )
}
