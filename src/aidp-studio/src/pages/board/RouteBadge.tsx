import type { TicketRoute } from '../../api/types'
import { Icon, type IconName } from '../../components/ui/Icon'
import { routeInfo } from './columns'

const ROUTE_STYLE: Record<TicketRoute, { icon: IconName; className: string }> = {
  code: { icon: 'code', className: 'bg-sky-950/60 text-sky-300' },
  art: { icon: 'art', className: 'bg-fuchsia-950/60 text-fuchsia-300' },
  map: { icon: 'map', className: 'bg-emerald-950/60 text-emerald-300' },
  doc: { icon: 'doc', className: 'bg-amber-950/60 text-amber-300' },
  audio: { icon: 'audio', className: 'bg-violet-950/60 text-violet-300' },
}

const UNKNOWN_STYLE: { icon: IconName; className: string } = { icon: 'code', className: 'bg-zinc-800 text-zinc-300' }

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
