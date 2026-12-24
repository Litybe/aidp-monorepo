import { Button } from '../../components/ui/Button'
import { Select, TextInput } from '../../components/ui/Fields'
import { lazy, Suspense, useMemo, useRef, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { apiPost } from '../../api/http'
import { routes } from '../../api/actions'
import { queryKeys } from '../../api/queries'
import { showToast } from '../../lib/toast'
import { dropMove } from './dropMove'
import { useQueue, useTickets } from '../../api/f1queries'
import type { ColumnId, Ticket, TicketRoute } from '../../api/types'
import { Flip } from '../../components/ui/Flip'
import { Icon } from '../../components/ui/Icon'
import { PageHeader } from '../../components/ui/PageHeader'
import { useIsMobile } from '../../lib/media'
import { ListView, RoadmapView, SavedViews, useStoredFilters, useStoredView, ViewSwitch } from './BoardViews'
import { activeFilterCount, buildBoard, COLUMNS, filterOptions, type Filters, kindCounts, NO_FILTERS, ROUTE_ICON } from './columns'
import { Column } from './Column'
import { TicketPanel } from './TicketPanel'
import { KindFilter, Toolbar, useStoredKind } from './Toolbar'
import { listTickets, type Sort } from './views'
import { Skeleton } from '../../components/ui/Skeleton'

/** The phone view is its own chunk: the desktop never loads it. */
const BoardMobile = lazy(() => import('./BoardMobile'))
const GlobalRunDialog = lazy(() => import('../../components/run/GlobalRunDialog'))

const NO_QUEUE: never[] = []

function BoardDesktop() {
  const tickets = useTickets()
  const queue = useQueue().data ?? NO_QUEUE
  const [kind, setKind] = useStoredKind()
  const [view, setView] = useStoredView()
  const [other, setFilters] = useStoredFilters()
  const [sort, setSort] = useState<Sort>({ key: 'key', dir: 'desc' })
  const [selectedKey, setSelectedKey] = useState<string | null>(null)
  const [runDialog, setRunDialog] = useState(false)
  const filters = useMemo(() => ({ ...other, kind }), [other, kind])
  const data = tickets.data
  const columns = useRef<HTMLDivElement>(null)
  const options = useMemo(() => filterOptions(data ?? []), [data])
  const board = useMemo(() => buildBoard(data ?? [], filters), [data, filters])
  const counts = useMemo(() => kindCounts(data ?? [], filters), [data, filters])
  const patch = (change: Partial<Filters>) => setFilters((prev) => ({ ...prev, ...change }))
  const select = (ticket: Ticket) => setSelectedKey((cur) => (cur === ticket.key ? null : ticket.key))
  const queryClient = useQueryClient()
  const move = (ticketKey: string, column: ColumnId) => {
    const { route, body } = dropMove(column)
    const path = route === 'force' ? routes.ticketForce(ticketKey) : routes.ticketStatus(ticketKey)
    apiPost(path, body)
      .catch((error: unknown) => {
        showToast(`Déplacement impossible : ${error instanceof Error ? error.message : String(error)}`)
        void queryClient.invalidateQueries({ queryKey: queryKeys.tickets })
      })
  }
  const filtering = activeFilterCount(filters) + (filters.route ? 1 : 0) + (kind === 'all' ? 0 : 1) > 0
  const selectedTicket = useMemo(() => (selectedKey ? data?.find((t) => t.key === selectedKey) ?? null : null), [data, selectedKey])

  return (
    <section className="flex h-full min-h-0 flex-col">
      <PageHeader title="Board" />
      <div className="flex flex-wrap items-center gap-2 border-b border-line bg-panel px-3 py-2">
        <ViewSwitch value={view} onChange={setView} />
        <label className="relative flex items-center">
          <Icon name="search" size={13} className="pointer-events-none absolute left-2 text-ink-faint" />
          <TextInput
            type="search"
            aria-label="Rechercher"
            placeholder="Filtrer par titre ou n°"
            className="h-[26px] w-48 py-0 pl-7 text-xs"
            value={filters.query}
            onChange={(event) => patch({ query: event.target.value })}
          />
        </label>
        <KindFilter value={kind} counts={counts} onChange={setKind} />
        <Select className="h-[26px] py-0 text-xs" aria-label="Filtrer par route" value={filters.route} onChange={(event) => patch({ route: event.target.value as TicketRoute | '' })}>
          <option value="">Route toutes</option>
          {(Object.keys(ROUTE_ICON) as TicketRoute[]).map((route) => (
            <option key={route} value={route}>
              {ROUTE_ICON[route].label}
            </option>
          ))}
        </Select>
        <Select className="h-[26px] py-0 text-xs" aria-label="Filtrer par milestone" value={filters.milestone} onChange={(event) => patch({ milestone: event.target.value })}>
          <option value="">Jalon tous</option>
          {options.milestones.map((title) => (
            <option key={title} value={title}>
              {title}
            </option>
          ))}
        </Select>
        <Select className="h-[26px] py-0 text-xs" aria-label="Filtrer par label" value={filters.label} onChange={(event) => patch({ label: event.target.value })}>
          <option value="">Étiquette</option>
          {options.labels.map((label) => (
            <option key={label} value={label}>
              {label}
            </option>
          ))}
        </Select>
        {filtering ? (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              setFilters(NO_FILTERS)
              setKind('all')
            }}
          >
            <Icon name="x" size={12} />
            Effacer
          </Button>
        ) : null}
        <SavedViews
          view={view}
          filters={filters}
          onApply={(saved) => {
            setView(saved.view)
            setFilters(saved.filters)
            setKind(saved.filters.kind)
          }}
        />
        <div className="ml-auto">
          <Toolbar showDispatcher={false} />
        </div>
      </div>
      {tickets.isPending ? <Skeleton className="px-3" /> : null}
      {tickets.isError ? <p className="px-3 py-2 text-err">Tickets illisibles : {tickets.error.message}</p> : null}
      {data ? (
        <div className="flex min-h-0 flex-1 overflow-hidden">
          {view === 'kanban' ? (
            <div ref={columns} className="flex min-w-0 flex-1 snap-x overflow-x-auto" role="group" aria-label="Colonnes du board">
              <Flip root={columns} watch={data} />
              {COLUMNS.map((column) => (
                <Column
                  key={column.id}
                  id={column.id}
                  label={column.label}
                  tickets={board[column.id]}
                  queue={queue}
                  selectedKey={selectedKey}
                  onSelect={select}
                  onAdd={() => setRunDialog(true)}
                  onMove={move}
                />
              ))}
            </div>
          ) : view === 'list' ? (
            <ListView
              tickets={listTickets(data, filters, sort)}
              sort={sort}
              onSort={(key) => setSort((s) => ({ key, dir: s.key === key && s.dir === 'asc' ? 'desc' : 'asc' }))}
              selectedKey={selectedKey}
              onSelect={select}
            />
          ) : (
            <RoadmapView tickets={data} filters={filters} selectedKey={selectedKey} onSelect={select} />
          )}
          {selectedTicket ? <TicketPanel ticket={selectedTicket} queue={queue} onClose={() => setSelectedKey(null)} /> : null}
        </div>
      ) : null}
      {runDialog ? (
        <Suspense fallback={null}>
          <GlobalRunDialog onClose={() => setRunDialog(false)} />
        </Suspense>
      ) : null}
    </section>
  )
}

export default function BoardPage() {
  const mobile = useIsMobile()
  return mobile ? (
    <Suspense fallback={null}>
      <BoardMobile />
    </Suspense>
  ) : (
    <BoardDesktop />
  )
}
