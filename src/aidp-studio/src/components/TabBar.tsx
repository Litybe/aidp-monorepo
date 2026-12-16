import { useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { lazy, Suspense, useState } from 'react'
import { prefetchProps } from '../pages/prefetchProps'
import { InboxBadge } from './InboxBadge'
import { MemoryBadge } from './MemoryBadge'
import { MORE_ITEMS, TAB_ITEMS, type NavItem } from './nav'
import { Icon } from './ui/Icon'

const NewSessionSheet = lazy(() => import('../pages/sessions/NewConversationDialog'))

const TAB = 'relative flex min-h-14 flex-1 flex-col items-center justify-center gap-0.5 px-1 text-[11.5px] text-ink-muted'
const ACTIVE = { className: 'font-semibold text-ink after:absolute after:top-1.5 after:left-[calc(50%+12px)] after:size-1.5 after:rounded-full after:bg-accent' }

function Badge({ kind }: { kind: NavItem['badge'] }) {
  if (!kind) return null
  const className = 'absolute left-1/2 top-1.5 ml-1'
  return kind === 'inbox' ? <InboxBadge className={className} /> : <MemoryBadge className={className} />
}

/** Phone navigation: fixed bottom bar with icons; the rarely used pages sit behind « Plus… ». */
export function TabBar() {
  const client = useQueryClient()
  const [open, setOpen] = useState(false)
  const [launching, setLaunching] = useState(false)
  return (
    <nav className="relative shrink-0 border-t border-line bg-panel pb-[env(safe-area-inset-bottom)]" aria-label="Navigation">
      {open ? (
        <ul className="absolute bottom-full right-2 mb-1 w-56 overflow-hidden rounded-card border border-line-strong bg-card shadow-[var(--shadow-popover)]">
          <li>
            <button
              type="button"
              className="flex min-h-12 w-full items-center gap-3 border-b border-line px-4 text-left font-medium text-accent hover:bg-raised"
              onClick={() => {
                setOpen(false)
                setLaunching(true)
              }}
            >
              <Icon name="plus" size={17} />
              <span>Nouvelle conversation</span>
            </button>
          </li>
          {MORE_ITEMS.map((item) => (
            <li key={item.to}>
              <Link
                to={item.to}
                {...prefetchProps(item.to, client)}
                className="flex min-h-12 items-center gap-3 px-4 text-ink-muted"
                activeProps={{ className: 'text-ink bg-raised' }}
                onClick={() => setOpen(false)}
              >
                <Icon name={item.icon} size={17} className="text-ink-faint" />
                <span className="flex-1">{item.label}</span>
                {item.badge === 'memory' ? <MemoryBadge /> : null}
              </Link>
            </li>
          ))}
        </ul>
      ) : null}
      <div className="flex">
        {TAB_ITEMS.map((item) => (
          <Link key={item.to} to={item.to} {...prefetchProps(item.to, client)} className={TAB} activeProps={ACTIVE} activeOptions={{ exact: item.to === '/' }}>
            <Icon name={item.icon} size={20} />
            <Badge kind={item.badge} />
            {item.label}
          </Link>
        ))}
        <button type="button" className={`${TAB} ${open ? 'text-ink' : ''}`} aria-expanded={open} onClick={() => setOpen((value) => !value)}>
          <Icon name="dots" size={20} />
          Plus…
        </button>
      </div>
      {launching ? (
        <Suspense fallback={null}>
          <NewSessionSheet onClose={() => setLaunching(false)} />
        </Suspense>
      ) : null}
    </nav>
  )
}
