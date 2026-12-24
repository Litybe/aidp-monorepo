import { memo } from 'react'
import { useChangeCount } from '../lib/useChangeCount'
import { useProposedCount } from '../pages/memory/queries'

/** Number of memory proposals waiting for approval; nothing when none, or while the daemon has no P6 route. */
export const MemoryBadge = memo(function MemoryBadge({ className = '' }: { className?: string }) {
  const count = useProposedCount().data ?? 0
  const changes = useChangeCount(count)
  if (count === 0) return null
  return (
    <span
      key={changes}
      className={`${changes > 0 ? 'anim-bump' : ''} inline-flex min-w-5 items-center justify-center overflow-hidden rounded-xs bg-raised px-1.5 py-px font-sans text-[11px] font-medium leading-4 text-ink tabular-nums ${className}`}
      aria-label={`${count} propositions de mémoire`}
    >
      <span className={changes > 0 ? 'anim-digit' : ''}>{count}</span>
    </span>
  )
})
