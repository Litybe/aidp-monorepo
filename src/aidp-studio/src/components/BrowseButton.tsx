import { nativeAvailable, pickFolder } from '../desk/native'
import { BUTTON } from './ui/classes'

/** « Parcourir… »: native folder dialog of the Desk shell; renders nothing in the web and android builds. */
export function BrowseButton({ onPick, className = '' }: { onPick: (path: string) => void; className?: string }) {
  if (!nativeAvailable()) return null
  return (
    <button type="button" className={`${BUTTON} ${className}`} onClick={() => void pickFolder().then((path) => path && onPick(path))}>
      Parcourir…
    </button>
  )
}
