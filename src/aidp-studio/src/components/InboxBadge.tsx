import { memo } from 'react'
import { useChangeCount } from '../lib/useChangeCount'
import { useInboxTotal } from '../api/f1queries'

/** Number of inbox items waiting for a decision; nothing when there is none. */
export const InboxBadge = memo(function InboxBadge({ className = '' }: { className?: string }) {
  const count = useInboxTotal()
  const changes = useChangeCount(count)
  if (count === 0) return null
  return (
    <span
      key={changes}
      className={`${changes > 0 ? 'anim-bump' : ''} inline-flex min-w-5 items-center justify-center overflow-hidden rounded-xs bg-accent px-1.5 py-px font-sans text-[11px] font-medium leading-4 text-on-accent tabular-nums ${className}`}
      aria-label={`${count} en attente`}
    >
      <span className={changes > 0 ? 'anim-digit' : ''}>{count}</span>
    </span>
  )
})
