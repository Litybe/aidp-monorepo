import type { TicketRoute } from '../../api/types'
import { Icon, type IconName } from '../../components/ui/Icon'
import { routeInfo } from './columns'

const ROUTE_STYLE: Record<TicketRoute, { icon: IconName; className: string }> = {
  code: { icon: 'code', className: 'text-ink-muted' },
  art: { icon: 'art', className: 'text-ink-muted' },
  map: { icon: 'map', className: 'text-ink-muted' },
  doc: { icon: 'doc', className: 'text-ink-muted' },
  audio: { icon: 'audio', className: 'text-ink-muted' },
}

const UNKNOWN_STYLE: { icon: IconName; className: string } = { icon: 'code', className: 'text-ink-faint' }

/** The route of a ticket as a small tinted square with its icon; the label stays for readers. */
export function RouteBadge({ route, size = 'sm' }: { route: TicketRoute; size?: 'sm' | 'md' }) {
  const style = (ROUTE_STYLE as Partial<Record<string, { icon: IconName; className: string }>>)[route] ?? UNKNOWN_STYLE
  const label = routeInfo(route).label
  return (
    <span
      className={`inline-flex shrink-0 items-center justify-center rounded ${size === 'md' ? 'size-7' : 'size-5'} ${style.className}`}
      title={label}
      aria-label={`Route ${label}`}
    >
      <Icon name={style.icon} size={size === 'md' ? 15 : 12} />
    </span>
  )
}
