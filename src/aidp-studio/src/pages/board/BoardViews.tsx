import { useState } from 'react'
import type { Ticket } from '../../api/types'
import { StatusIcon } from '../../components/StatusIcon'
import { BUTTON, BUTTON_GHOST, INPUT, SELECT } from '../../components/ui/classes'
import { displayTitle, routeInfo, routeOf, ticketNumber, type Filters } from './columns'
import { ticketIconStatus } from './ticketStatus'
import {
  columnLabel,
  isDone,
  parseFilters,
  parseSavedViews,
  parseView,
  removeView,
  roadmap,
  upsertView,
  VIEWS,
  type Sort,
  type SavedView,
  type SortKey,
  type ViewId,
} from './views'

/** A value kept in localStorage (which may be missing or throw); `parse` repairs whatever is stored. */
export function useStored<T>(key: string, parse: (raw: string | null) => T): [T, (next: T | ((prev: T) => T)) => void] {
  const [value, setValue] = useState<T>(() => {
    try {
      return parse(localStorage.getItem(key))
    } catch {
      return parse(null)
    }
  })
  const set = (next: T | ((prev: T) => T)) => {
    setValue((prev) => {
      const resolved = typeof next === 'function' ? (next as (prev: T) => T)(prev) : next
      try {
        localStorage.setItem(key, JSON.stringify(resolved))
      } catch {
        // Private window or blocked storage: the choice just is not kept.
      }
      return resolved
    })
  }
  return [value, set]
}

export const useStoredView = () => useStored<ViewId>('aidp.board.view', parseView)
export const useStoredFilters = () => useStored<Filters>('aidp.board.filters', parseFilters)
const useSavedViews = () => useStored<SavedView[]>('aidp.board.savedViews', parseSavedViews)

export function ViewSwitch({ value, onChange }: { value: ViewId; onChange: (view: ViewId) => void }) {
  return (
    <div role="group" aria-label="Vue du board" className="inline-flex h-7 overflow-hidden rounded-sm border border-line-strong bg-card text-[12.5px] pointer-coarse:h-11">
      {VIEWS.map((view, idx) => (
        <button
          key={view.id}
          type="button"
          aria-pressed={value === view.id}
          className={`px-2.5 ${idx > 0 ? 'border-l border-line-strong' : ''} ${value === view.id ? 'bg-raised font-semibold text-ink' : 'text-ink-muted hover:bg-raised/60 hover:text-ink'}`}
          onClick={() => onChange(view.id)}
        >
          {view.label}
        </button>
      ))}
    </div>
  )
}

/** Named views (current view + filters): save, apply, delete. */
export function SavedViews({ view, filters, onApply }: { view: ViewId; filters: Filters; onApply: (saved: SavedView) => void }) {
  const [saved, setSaved] = useSavedViews()
  const [current, setCurrent] = useState('')
  const [naming, setNaming] = useState(false)
  const [name, setName] = useState('')
  const save = () => {
    const trimmed = name.trim()
    if (!trimmed) return
    setSaved(upsertView(saved, { name: trimmed, view, filters }))
    setCurrent(trimmed)
    setNaming(false)
    setName('')
  }
  return (
    <div className="flex flex-wrap items-center gap-2" role="group" aria-label="Vues sauvegardées">
      {saved.length > 0 ? (
        <select
          className={`${SELECT} h-[26px] py-0 text-xs pointer-coarse:h-11`}
          aria-label="Appliquer une vue sauvegardée"
          value={current}
          onChange={(event) => {
            setCurrent(event.target.value)
            const found = saved.find((v) => v.name === event.target.value)
            if (found) onApply(found)
          }}
        >
          <option value="">Vues…</option>
          {saved.map((v) => (
            <option key={v.name} value={v.name}>
              {v.name}
            </option>
          ))}
        </select>
      ) : null}
      {current ? (
        <button
          type="button"
          className={`${BUTTON_GHOST} h-[26px] px-2 text-xs`}
          onClick={() => {
            setSaved(removeView(saved, current))
            setCurrent('')
          }}
        >
          Supprimer « {current} »
        </button>
      ) : null}
      {naming ? (
        <form
          className="flex items-center gap-1.5"
          onSubmit={(event) => {
            event.preventDefault()
            save()
          }}
        >
          <input
            autoFocus
            aria-label="Nom de la vue"
            placeholder="Nom de la vue"
            maxLength={40}
            className={`${INPUT} h-[26px] w-36 py-0 text-xs pointer-coarse:h-11`}
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
          <button type="submit" className={`${BUTTON} h-[26px] px-2 text-xs`} disabled={!name.trim()}>
            Enregistrer
          </button>
          <button type="button" className={`${BUTTON_GHOST} h-[26px] px-2 text-xs`} onClick={() => setNaming(false)}>
            Annuler
          </button>
        </form>
      ) : (
        <button type="button" className={`${BUTTON_GHOST} h-[26px] px-2 text-xs`} onClick={() => setNaming(true)}>
          Enregistrer la vue
        </button>
      )}
    </div>
  )
}

const HEADERS: readonly { key: SortKey; label: string; hide?: string }[] = [
  { key: 'key', label: 'N°' },
  { key: 'title', label: 'Titre' },
  { key: 'column', label: 'Statut' },
  { key: 'route', label: 'Route' },
  { key: 'milestone', label: 'Jalon' },
  { key: 'priority', label: 'Priorité' },
]

/** Dense sortable table; the whole row opens the ticket, the number is the keyboard target. */
export function ListView({
  tickets,
  sort,
  onSort,
  selectedKey,
  onSelect,
}: {
  tickets: readonly Ticket[]
  sort: Sort
  onSort: (key: SortKey) => void
  selectedKey: string | null
  onSelect: (ticket: Ticket) => void
}) {
  if (tickets.length === 0) return <p className="px-3 py-3 text-ink-muted">Aucun ticket.</p>
  return (
    <div className="min-h-0 min-w-0 flex-1 overflow-auto">
      <table className="w-full min-w-[640px] border-collapse text-left text-[13px]">
        <thead className="sticky top-0 bg-panel">
          <tr className="border-b border-line-strong text-[11px] font-semibold uppercase tracking-wider text-ink-faint">
            {HEADERS.map((h) => (
              <th key={h.key} scope="col" aria-sort={sort.key === h.key ? (sort.dir === 'asc' ? 'ascending' : 'descending') : 'none'} className="p-0">
                <button type="button" className="flex min-h-8 w-full items-center gap-1 px-2.5 text-left uppercase pointer-coarse:min-h-11 hover:text-ink" onClick={() => onSort(h.key)}>
                  {h.label}
                  {sort.key === h.key ? <span aria-hidden>{sort.dir === 'asc' ? '↑' : '↓'}</span> : null}
                </button>
              </th>
            ))}
            <th scope="col" className="px-2.5">
              Étiquettes
            </th>
          </tr>
        </thead>
        <tbody>
          {tickets.map((ticket) => (
            <tr
              key={ticket.key}
              data-testid={`row-${ticket.key}`}
              aria-selected={selectedKey === ticket.key}
              className={`h-8 cursor-pointer border-b border-line pointer-coarse:h-11 hover:bg-raised/60 ${selectedKey === ticket.key ? 'bg-raised' : ''}`}
              onClick={() => onSelect(ticket)}
            >
              <td className="px-2.5 font-mono text-xs whitespace-nowrap text-ink-muted">
                <button type="button" className="min-h-8 pointer-coarse:min-h-11 pointer-coarse:min-w-11" aria-label={`Ouvrir ${ticketNumber(ticket)}`} onClick={(event) => { event.stopPropagation(); onSelect(ticket) }}>
                  {ticketNumber(ticket)}
                </button>
              </td>
              <td className="max-w-[360px] truncate px-2.5 text-ink">{displayTitle(ticket.summary)}</td>
              <td className="px-2.5 whitespace-nowrap text-ink-soft">
                <span className="inline-flex items-center gap-1.5">
                  <StatusIcon status={ticketIconStatus(ticket)} size={14} />
                  {columnLabel(ticket)}
                </span>
              </td>
              <td className="px-2.5 whitespace-nowrap text-ink-soft">{routeInfo(routeOf(ticket)).label}</td>
              <td className="px-2.5 whitespace-nowrap text-ink-soft">{ticket.milestone?.title ?? '—'}</td>
              <td className="px-2.5 whitespace-nowrap text-ink-soft">{ticket.priority ?? '—'}</td>
              <td className="max-w-[200px] truncate px-2.5 text-xs text-ink-muted">{(ticket.labels ?? []).join(', ')}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

const dateFr = (iso: string | null) => {
  const date = iso ? new Date(iso) : null
  return date && !Number.isNaN(date.getTime()) ? date.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short', year: 'numeric' }) : null
}

/** Tickets grouped by milestone (due date order) with a done/total progress bar. */
export function RoadmapView({
  tickets,
  filters,
  selectedKey,
  onSelect,
}: {
  tickets: readonly Ticket[]
  filters: Filters
  selectedKey: string | null
  onSelect: (ticket: Ticket) => void
}) {
  const groups = roadmap(tickets, filters)
  if (groups.length === 0) return <p className="px-3 py-3 text-ink-muted">Aucun ticket.</p>
  return (
    <div className="min-h-0 min-w-0 flex-1 overflow-auto">
      {groups.map((group) => {
        const title = group.title ?? 'Sans jalon'
        const due = dateFr(group.dueOn)
        const pct = group.total ? Math.round((group.done / group.total) * 100) : 0
        return (
          <section key={title} aria-label={`Jalon ${title}`} className="border-b border-line">
            <header className="flex flex-wrap items-center gap-x-3 gap-y-1 bg-panel px-3 py-2">
              <h2 className="text-sm font-semibold text-ink">{title}</h2>
              {due ? <span className="text-xs text-ink-muted">échéance {due}</span> : null}
              <span className="ml-auto font-pixel text-[11px] text-ink-muted tabular-nums">
                {group.done}/{group.total} terminés
              </span>
              <div role="progressbar" aria-label={`Progression ${title}`} aria-valuemin={0} aria-valuemax={group.total} aria-valuenow={group.done} className="h-1.5 w-full overflow-hidden rounded-xs bg-raised">
                <div className="h-full bg-ok" style={{ width: `${pct}%` }} />
              </div>
            </header>
            <ul>
              {group.tickets.map((ticket) => (
                <li key={ticket.key}>
                  <button
                    type="button"
                    aria-pressed={selectedKey === ticket.key}
                    className={`flex min-h-8 w-full items-center gap-2 px-3 text-left text-[13px] pointer-coarse:min-h-11 hover:bg-raised/60 ${selectedKey === ticket.key ? 'bg-raised' : ''} ${isDone(ticket) ? 'text-ink-muted' : 'text-ink'}`}
                    onClick={() => onSelect(ticket)}
                  >
                    <StatusIcon status={ticketIconStatus(ticket)} size={14} />
                    <span className="font-mono text-xs text-ink-muted">{ticketNumber(ticket)}</span>
                    <span className="min-w-0 flex-1 truncate">{displayTitle(ticket.summary)}</span>
                    <span className="shrink-0 text-xs text-ink-muted">{columnLabel(ticket)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </section>
        )
      })}
    </div>
  )
}
