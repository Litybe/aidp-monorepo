import { Button } from '../../components/ui/Button'
import { useVirtualizer } from '@tanstack/react-virtual'
import { memo, useRef, useState, type DragEvent } from 'react'
import type { ColumnId, QueueEntry, Ticket } from '../../api/types'
import { DOT_TONE } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { COLUMN_TONE } from './columns'
import { DRAG_TYPE } from './dropMove'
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
  onMove?: ((ticketKey: string, column: ColumnId) => void) | undefined
}

/** Drop target props of a column: highlights while a card is over it, then reports the dropped key. */
function useDropTarget(id: ColumnId, tickets: readonly Ticket[], onMove: ColumnProps['onMove']) {
  const [over, setOver] = useState(false)
  const props = {
    onDragOver: (event: DragEvent<HTMLElement>) => {
      if (!onMove || !event.dataTransfer.types.includes(DRAG_TYPE)) return
      event.preventDefault()
      event.dataTransfer.dropEffect = 'move'
      setOver(true)
    },
    onDragLeave: (event: DragEvent<HTMLElement>) => {
      if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(false)
    },
    onDrop: (event: DragEvent<HTMLElement>) => {
      setOver(false)
      const key = event.dataTransfer.getData(DRAG_TYPE)
      if (!onMove || !key) return
      event.preventDefault()
      if (!tickets.some((ticket) => ticket.key === key)) onMove(key, id)
    },
  }
  return { over, props }
}

/** One state of the board: a tinted header with the count, then the cards (virtualised when many). */
export const Column = memo(function Column({ id, label, tickets, queue, selectedKey, onSelect, onAdd, onMove }: ColumnProps) {
  const dot = DOT_TONE[COLUMN_TONE[id]]
  const empty = tickets.length === 0
  const { over, props: drop } = useDropTarget(id, tickets, onMove)
  const ring = over ? 'ring-2 ring-inset ring-accent bg-accent/10' : ''
  // An empty column folds into a thin strip: label and zero, no body.
  if (empty) {
    return (
      <section
        className={`flex w-9 shrink-0 flex-col items-center gap-2 border-r border-line bg-panel/40 py-2.5 text-xs text-ink-faint ${ring}`}
        aria-label={label}
        {...drop}
      >
        <span aria-hidden="true" className={`size-2 rounded-full ${dot}`} />
        <h2 className="font-medium [writing-mode:vertical-rl]">{label}</h2>
        <span className="tabular-nums">0</span>
      </section>
    )
  }
  return (
    <section
      data-flip-group={id}
      className={`flex min-h-0 w-[256px] flex-1 shrink-0 snap-start flex-col border-r border-line bg-panel ${ring}`}
      aria-label={label}
      {...drop}
    >
      <h2 className="sticky top-0 z-10 flex h-[34px] shrink-0 items-center gap-2 border-b border-line bg-panel px-2.5 text-[13px] font-semibold text-ink">
        <span aria-hidden="true" className={`size-2 rounded-full ${dot}`} />
        {label}
        <span className="font-sans text-xs font-medium text-ink-faint tabular-nums">{tickets.length}</span>
        {onAdd ? (
          <Button
            onClick={onAdd}
            aria-label={`Nouveau run dans ${label}`}
            title="Nouveau run"
            variant="icon"
            size="sm"
            className="ml-auto"
          >
            <Icon name="plus" size={14} />
          </Button>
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
