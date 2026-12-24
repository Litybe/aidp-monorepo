import { revealNext } from '../../lib/motion'

/** Still blocks in place of content being loaded; they only show after 150 ms, so a quick answer never flashes. */
export function Skeleton({ label = 'Chargement…', className = '' }: { label?: string; className?: string }) {
  return (
    <div ref={revealNext} className={`anim-late relative space-y-2.5 py-1 ${className}`}>
      <span className="sr-only">{label}</span>
      <div className="h-3 w-2/5 rounded-xs bg-raised" />
      <div className="h-3 rounded-xs bg-raised" />
      <div className="h-3 w-4/5 rounded-xs bg-raised" />
    </div>
  )
}
