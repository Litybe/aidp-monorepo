import { useVirtualizer } from '@tanstack/react-virtual'
import { memo, useRef } from 'react'
import type { ColumnId, QueueEntry, Ticket } from '../../api/types'
import { DOT_TONE } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { COLUMN_TONE } from './columns'
import { TicketCard } from './TicketCard'

/** Above this many cards a column renders only the visible ones. */
export const VIRTUALIZE_ABOVE = 50
const CARD_ESTIMATE_PX = 68
const OVERSCAN = 6

function VirtualCards({
  tickets,
  queue,
  selectedKey,
  onSelect,
}: {
  tickets: readonly Ticket[]
  queue: readonly QueueEntry[]
  selectedKey?: string | null | undefined
  onSelect?: ((ticket: Ticket) => void) | undefined
}) {
  const scrollRef = useRef<HTMLDivElement>(null)
  // TanStack Virtual returns functions that change identity; nothing here is memoised from them.
  // eslint-disable-next-line react-hooks/incompatible-library
  const virtualizer = useVirtualizer({
    count: tickets.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => CARD_ESTIMATE_PX,
    overscan: OVERSCAN,
    getItemKey: (index) => tickets[index]?.key ?? index,
  })
  return (
    <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto p-1.5" data-testid="virtual-list">
      <div className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map((item) => {
          const ticket = tickets[item.index]
          if (!ticket) return null
          return (
            <div
              key={item.key}
              ref={virtualizer.measureElement}
              data-index={item.index}
              className="absolute left-0 top-0 w-full pb-1"
              style={{ transform: `translateY(${item.start}px)` }}
            >
              <TicketCard ticket={ticket} queue={queue} selected={selectedKey === ticket.key} onSelect={onSelect} />
            </div>
          )
        })}
      </div>
    </div>
  )
}

interface ColumnProps {
  id: ColumnId
  label: string
  tickets: readonly Ticket[]
  queue: readonly QueueEntry[]
  selectedKey?: string | null | undefined
  onSelect?: ((ticket: Ticket) => void) | undefined
  onAdd?: (() => void) | undefined
}

/** One state of the board: a tinted header with the count, then the cards (virtualised when many). */
export const Column = memo(function Column({ id, label, tickets, queue, selectedKey, onSelect, onAdd }: ColumnProps) {
  const dot = DOT_TONE[COLUMN_TONE[id]]
  const empty = tickets.length === 0
  // An empty column folds into a thin strip: label and zero, no body.
  if (empty) {
    return (
      <section
        className="flex w-9 shrink-0 flex-col items-center gap-2 border-r border-line bg-panel/40 py-2.5 text-xs text-ink-faint"
        aria-label={label}
      >
        <span aria-hidden="true" className={`size-2 rounded-full ${dot}`} />
        <h2 className="font-medium [writing-mode:vertical-rl]">{label}</h2>
        <span className="tabular-nums">0</span>
      </section>
    )
  }
  return (
    <section
      className="flex min-h-0 w-[256px] flex-1 shrink-0 snap-start flex-col border-r border-line bg-panel"
      aria-label={label}
    >
      <h2 className="sticky top-0 z-10 flex h-[34px] shrink-0 items-center gap-2 border-b border-line bg-panel px-2.5 text-[13px] font-semibold text-ink">
        <span aria-hidden="true" className={`size-2 rounded-full ${dot}`} />
        {label}
        <span className="font-pixel text-xs font-medium text-ink-faint tabular-nums">{tickets.length}</span>
        {onAdd ? (
          <button
            type="button"
            onClick={onAdd}
            aria-label={`Nouveau run dans ${label}`}
            title="Nouveau run"
            className="ml-auto flex size-6 items-center justify-center rounded-sm text-ink-faint hover:bg-raised hover:text-ink"
          >
            <Icon name="plus" size={14} />
          </button>
        ) : null}
      </h2>
      {tickets.length > VIRTUALIZE_ABOVE ? (
        <VirtualCards tickets={tickets} queue={queue} selectedKey={selectedKey} onSelect={onSelect} />
      ) : (
        <div className="flex min-h-0 flex-1 flex-col gap-1 overflow-auto p-1.5">
          {tickets.map((ticket) => (
            <TicketCard key={ticket.key} ticket={ticket} queue={queue} selected={selectedKey === ticket.key} onSelect={onSelect} />
          ))}
        </div>
      )}
    </section>
  )
})
