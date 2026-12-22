import { useEffect, useRef, useState, type ReactNode } from 'react'
import { useIsMobile } from '../../lib/media'
import { useDismiss } from '../../lib/useDismiss'
import { BottomSheet } from '../BottomSheet'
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
  disabled?: boolean | undefined
  children: (close: () => void) => ReactNode
}

/** A trigger and its anchored panel: a press outside or Escape closes it. */
export function Popover({ label, panelLabel = label, title, trigger, className = POPOVER_TRIGGER, role = 'dialog', side = 'bottom', align = 'left', panelClass = 'w-72 p-1.5', sheet = false, disabled, children }: PopoverProps) {
  const [open, setOpen] = useState(false)
  const root = useRef<HTMLDivElement>(null)
  const asSheet = useIsMobile() && sheet
  const button = useRef<HTMLButtonElement>(null)
  const close = () => setOpen(false)
  // A focused field that goes away with the panel leaves the focus on the page: back to the trigger.
  useEffect(() => {
    if (!open) return
    const trigger = button.current
    return () => {
      if (document.activeElement === document.body) trigger?.focus()
    }
  }, [open])
  useDismiss(root, open, close)
  return (
    <div ref={root} className="relative min-w-0 shrink-0">
      <button ref={button} type="button" aria-label={label} aria-haspopup={role} aria-expanded={open} title={title} disabled={disabled} className={className} onClick={() => setOpen((value) => !value)}>
        {trigger}
      </button>
      {!open ? null : asSheet ? (
        <BottomSheet title={panelLabel} onClose={close}>
          {children(close)}
        </BottomSheet>
      ) : (
        <div role={role} aria-label={panelLabel} className={`absolute z-40 max-w-[calc(100vw-1rem)] rounded-card border border-line-strong bg-card shadow-[var(--shadow-popover)] ${side === 'top' ? 'bottom-full mb-2' : 'top-full mt-1'} ${align === 'right' ? 'right-0' : 'left-0'} ${panelClass}`}>
          {children(close)}
        </div>
      )}
    </div>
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
