import { useCopy } from '../lib/clipboard'
import { Button } from './ui/Button'
import { Icon } from './ui/Icon'

/** Copies a text; the icon turns into a drawn check for a moment. */
export function CopyButton({ text, label = 'Copier', size = 14, className = '' }: { text: string; label?: string; size?: number; className?: string }) {
  const { copied, copy } = useCopy()
  return (
    <Button variant="icon" className={className} title={label} aria-label={label} onClick={() => copy(text)}>
      <Icon name={copied ? 'check' : 'copy'} size={size} className={copied ? 'anim-draw text-ok' : ''} />
    </Button>
  )
}
