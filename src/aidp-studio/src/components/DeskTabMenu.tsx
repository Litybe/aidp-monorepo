import type { DeskWindowInfo } from '../desk/native'
import { Menu, MenuItem } from './ui/Menu'

interface DeskTabMenuProps {
  at: { x: number; y: number }
  windows: readonly DeskWindowInfo[]
  /** The only tab of the window: it can neither be detached nor lose siblings. */
  sole: boolean
  onDetach: () => void
  onMove: (windowLabel: string) => void
  onCloseTab: () => void
  onCloseOthers: () => void
  onClose: () => void
}

/** Right-click menu of a Desk tab. */
export function DeskTabMenu({ at, windows, sole, onDetach, onMove, onCloseTab, onCloseOthers, onClose }: DeskTabMenuProps) {
  return (
    <Menu label="Onglet" anchor={at} onClose={onClose} className="w-56">
      <MenuItem disabled={sole} onClick={onDetach}>Détacher dans une fenêtre</MenuItem>
      {windows.map((target) => (
        <MenuItem key={target.label} onClick={() => onMove(target.label)}>
          <span className="truncate">Déplacer vers {target.title || target.label}</span>
        </MenuItem>
      ))}
      <MenuItem onClick={onCloseTab}>Fermer</MenuItem>
      <MenuItem disabled={sole} onClick={onCloseOthers}>Fermer les autres</MenuItem>
    </Menu>
  )
}
