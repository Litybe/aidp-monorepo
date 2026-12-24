import { Menu as MenuPrimitive } from '@base-ui/react/menu'
import { cn } from 'cn'
import { useMemo, type ReactNode } from 'react'
import { leavePop } from '../../lib/motion'
import { MENU_ITEM, POPUP } from './classes'

interface MenuProps {
  label: string
  /** The element the menu hangs from, or the point of a right click. */
  anchor: Element | { x: number; y: number }
  onClose: () => void
  /** Width of the menu. */
  className?: string
  children: ReactNode
}

/** A menu of actions, mounted while open: arrows and first letters move, Enter picks, Escape or a press outside closes. */
export function Menu({ label, anchor, onClose, className = 'min-w-44', children }: MenuProps) {
  const element = anchor instanceof Element
  const target = useMemo(() => {
    if (anchor instanceof Element) return anchor
    const { x, y } = anchor
    const point = { x, y, left: x, right: x, top: y, bottom: y, width: 0, height: 0 }
    return { getBoundingClientRect: () => ({ ...point, toJSON: () => point }) }
  }, [anchor])
  return (
    <MenuPrimitive.Root open onOpenChange={(open) => { if (!open) onClose() }}>
      <MenuPrimitive.Portal>
        <MenuPrimitive.Positioner anchor={target} align={element ? 'end' : 'start'} sideOffset={element ? 4 : 0} collisionPadding={8} className="z-50">
          <MenuPrimitive.Popup ref={leavePop} aria-label={label} data-tab-ui className={cn(POPUP, 'p-1', className)}>
            {children}
          </MenuPrimitive.Popup>
        </MenuPrimitive.Positioner>
      </MenuPrimitive.Portal>
    </MenuPrimitive.Root>
  )
}

/** One action; picking it closes the menu. */
export function MenuItem({ onClick, disabled = false, danger = false, children }: { onClick: () => void; disabled?: boolean; danger?: boolean; children: ReactNode }) {
  return (
    <MenuPrimitive.Item disabled={disabled} onClick={onClick} className={cn(MENU_ITEM, 'cursor-default outline-none', danger && 'text-err')}>
      {children}
    </MenuPrimitive.Item>
  )
}

export function MenuSeparator() {
  return <MenuPrimitive.Separator className="my-1 h-px bg-line" />
}
