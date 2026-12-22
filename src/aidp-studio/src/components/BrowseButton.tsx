import { Button } from './ui/Button'
import { nativeAvailable, pickFolder } from '../desk/native'

/** « Parcourir… »: native folder dialog of the Desk shell; renders nothing in the web and android builds. */
export function BrowseButton({ onPick, className = '' }: { onPick: (path: string) => void; className?: string }) {
  if (!nativeAvailable()) return null
  return (
    <Button className={className} onClick={() => void pickFolder().then((path) => path && onPick(path))}>
      Parcourir…
    </Button>
  )
}
