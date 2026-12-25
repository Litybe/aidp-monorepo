import { Popover as PopoverPrimitive } from '@base-ui/react/popover'
import { cn } from 'cn'
import { useState, type ReactNode } from 'react'
import { useIsMobile } from '../../lib/media'
import { leavePop } from '../../lib/motion'
import { BottomSheet } from '../BottomSheet'
import { POPUP } from './classes'
import { Icon, type IconName } from './Icon'

/** A quiet text trigger: icon, label, chevron. */
export const POPOVER_TRIGGER =
  'flex h-[30px] max-w-60 min-w-0 items-center gap-1.5 rounded-md px-2 text-[13px] text-ink-soft hover:bg-raised hover:text-ink aria-expanded:bg-raised aria-expanded:text-ink disabled:opacity-50 pointer-coarse:h-11'

interface PopoverProps {
  /** Accessible name of the trigger. */
  label: string
  /** Title of the panel (default `label`). */
  panelLabel?: string
  title?: string
  trigger: ReactNode
  className?: string
  role?: 'dialog' | 'menu'
  side?: 'top' | 'bottom'
  align?: 'left' | 'right'
  /** Size and padding of the panel. */
  panelClass?: string
  /** On a phone the panel is a bottom sheet. */
  sheet?: boolean
  /** Optional action shown in the panel or bottom-sheet header beside `panelLabel`. */
  headerAction?: ReactNode
  disabled?: boolean | undefined
  children: (close: () => void) => ReactNode
}

/** A trigger and its anchored panel: a press outside or Escape closes it, focus goes back to the trigger. */
export function Popover({ label, panelLabel = label, title, trigger, className = POPOVER_TRIGGER, role = 'dialog', side = 'bottom', align = 'left', panelClass = 'w-72 p-1.5', sheet = false, headerAction, disabled = false, children }: PopoverProps) {
  const [open, setOpen] = useState(false)
  const asSheet = useIsMobile() && sheet
  const close = () => setOpen(false)
  return (
    <PopoverPrimitive.Root open={open && !asSheet} onOpenChange={setOpen}>
      <div className="relative min-w-0 shrink-0">
        <PopoverPrimitive.Trigger aria-label={label} aria-haspopup={role} title={title} disabled={disabled} className={className}>
          {trigger}
        </PopoverPrimitive.Trigger>
      </div>
      {open && asSheet ? (
        <BottomSheet title={panelLabel} headerAction={headerAction} onClose={close}>
          {children(close)}
        </BottomSheet>
      ) : (
        <Panel role={role} label={panelLabel} side={side} align={align === 'right' ? 'end' : 'start'} className={panelClass}>
          {headerAction ? (
            <div className="mb-1 flex items-center justify-between gap-2 border-b border-line px-1 pb-1">
              <span className="text-xs font-semibold text-ink">{panelLabel}</span>
              {headerAction}
            </div>
          ) : null}
          {children(close)}
        </Panel>
      )}
    </PopoverPrimitive.Root>
  )
}

function Panel({ role = 'dialog', label, side = 'bottom', align = 'end', anchor, className, children }: { role?: 'dialog' | 'menu'; label: string; side?: 'top' | 'bottom'; align?: 'start' | 'end'; anchor?: Element; className: string; children: ReactNode }) {
  return (
    <PopoverPrimitive.Portal>
      <PopoverPrimitive.Positioner side={side} align={align} anchor={anchor} sideOffset={4} collisionPadding={8} className="z-50">
        <PopoverPrimitive.Popup ref={leavePop} role={role} aria-label={label} className={cn(POPUP, 'max-w-[calc(100vw-1rem)]', className)}>
          {children}
        </PopoverPrimitive.Popup>
      </PopoverPrimitive.Positioner>
    </PopoverPrimitive.Portal>
  )
}

/** A panel hung from an element that is not its trigger, mounted while open. */
export function AnchoredPopover({ label, anchor, onClose, className, children }: { label: string; anchor: Element; onClose: () => void; className: string; children: ReactNode }) {
  return (
    <PopoverPrimitive.Root open onOpenChange={(open) => { if (!open) onClose() }}>
      <Panel label={label} anchor={anchor} className={className}>
        {children}
      </Panel>
    </PopoverPrimitive.Root>
  )
}

/** One row of a popover: icon, label, hint, and a check when `selected`. */
export function PopoverItem({ icon, label, hint, selected, role, onClick }: { icon?: IconName; label: string; hint?: ReactNode; selected?: boolean; role?: 'menuitem'; onClick: () => void }) {
  return (
    <button
      type="button"
      role={role}
      aria-pressed={selected}
      className={`flex min-h-8 w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs hover:bg-accent/10 hover:text-ink pointer-coarse:min-h-11 ${selected ? 'bg-accent/15 font-medium text-ink' : 'text-ink-muted'}`}
      onClick={onClick}
    >
      {icon ? <Icon name={icon} size={14} className="shrink-0" /> : null}
      <span className="min-w-0 flex-1 truncate" title={label}>
        {label}
      </span>
      {hint ? <span className="max-w-32 shrink-0 truncate text-ink-faint">{hint}</span> : null}
      {selected ? <Icon name="check" size={14} className="shrink-0 text-accent" /> : null}
    </button>
  )
}
