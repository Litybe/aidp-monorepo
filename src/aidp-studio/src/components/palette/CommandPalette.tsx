import { useNavigate } from '@tanstack/react-router'
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from 'react'
import { apiPost, routes, useApiAction } from '../../api/actions'
import { useChatSessions, useRemoteSessions, useTickets, useWorktrees } from '../../api/f1queries'
import { useDispatcherPaused, useProjects } from '../../api/queries'
import { showToast } from '../../lib/toast'
import { toggleTheme, useTheme } from '../../lib/theme'
import { buildSessionList } from '../../pages/sessions/sessionList'
import { loadMetas, openSessionInWorkspace } from '../../pages/sessions/sessionMeta'
import { Icon } from '../ui/Icon'
import { buildItems, type PaletteAction, type PaletteItem, type PaletteSession, type PaletteWorktree } from './items'

const NO_DATA: never[] = []

const GROUP_LABEL: Record<PaletteItem['kind'], string> = {
  'search-sessions': 'Historique',
  action: 'Actions',
  session: 'Sessions actives',
  worktree: 'Worktrees',
  page: 'Pages',
  ticket: 'Issues',
}

interface CommandPaletteProps {
  onClose: () => void
  /** « Nouveau run… » opens a dialog the layout owns. */
  onNewRun: () => void
}

/**
 * Ctrl K: type to jump to a page or an issue (`#214`, a word of the title), or run a global action.
 * Arrow keys move, Enter picks, Escape closes. Its own chunk: loaded on first use.
 */
export default function CommandPalette({ onClose, onNewRun }: CommandPaletteProps) {
  const navigate = useNavigate()
  const [query, setQuery] = useState('')
  const [index, setIndex] = useState(0)
  const dialogRef = useRef<HTMLDivElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const tickets = useTickets().data ?? NO_DATA
  const chats = useChatSessions().data ?? NO_DATA
  const remotes = useRemoteSessions().data ?? NO_DATA
  const projects = useProjects().data ?? NO_DATA
  const rawWorktrees = useWorktrees().data ?? NO_DATA
  const paused = useDispatcherPaused()
  const theme = useTheme()
  const sync = useApiAction(() => apiPost(routes.ticketsSync))
  const dispatcher = useApiAction((verb: 'pause' | 'resume') => apiPost(routes.dispatcher(verb), verb === 'pause' ? { paused: true } : undefined))
  const sessions = useMemo<PaletteSession[]>(() => {
    const projectNames = new Map(projects.map((p) => [p.id, p.name]))
    const metas = loadMetas()
    return buildSessionList(chats, remotes, projectNames)
      .filter((s) => s.bucket === 'input' || s.bucket === 'active')
      .slice(0, 6)
      .map((s) => ({
        id: s.id,
        title: s.kind === 'chat' ? metas[s.id]?.title || s.chat.title || s.chat.prompt || s.id : s.remote.name,
        hint: s.kind === 'chat' ? s.chat.provider || 'session' : 'remote',
      }))
  }, [chats, remotes, projects])
  const worktrees = useMemo<PaletteWorktree[]>(
    () => rawWorktrees.slice(0, 6).map((w) => ({ key: w.key, branch: w.branch || `feat/${w.key}`, path: w.path })),
    [rawWorktrees],
  )
  const items = useMemo(
    () => buildItems(query, tickets, paused, theme, sessions, worktrees),
    [query, tickets, paused, theme, sessions, worktrees],
  )
  const active = items[Math.min(index, Math.max(0, items.length - 1))]

  useEffect(() => {
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null
    input.current?.focus()
    return () => opener?.focus()
  }, [])

  const runAction = (action: PaletteAction) => {
    if (action === 'new-run') onNewRun()
    else if (action === 'sync') {
      sync.run()
      showToast('Synchronisation GitHub demandée.')
    } else if (action === 'toggle-theme') {
      const next = toggleTheme()
      showToast(next === 'light' ? 'Thème clair activé.' : 'Thème sombre activé.')
    } else {
      dispatcher.run(paused ? 'resume' : 'pause')
      showToast(paused ? 'Dispatcher relancé.' : 'Dispatcher mis en pause.')
    }
  }

  const pick = (item: PaletteItem | undefined) => {
    if (!item) return
    onClose()
    if (item.kind === 'page') void navigate({ to: item.to })
    else if (item.kind === 'session') {
      openSessionInWorkspace(item.sessionId)
      void navigate({ to: '/sessions' })
    } else if (item.kind === 'worktree' || item.kind === 'ticket') {
      void navigate({ to: '/issue/$key', params: { key: item.ticketKey } })
    } else if (item.kind === 'search-sessions') {
      void navigate({ to: '/search', search: { q: item.query } as never })
    } else runAction(item.action)
  }

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      setIndex((value) => (items.length === 0 ? 0 : (value + 1) % items.length))
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      setIndex((value) => (items.length === 0 ? 0 : (value - 1 + items.length) % items.length))
    } else if (event.key === 'Enter') {
      event.preventDefault()
      pick(active)
    } else if (event.key === 'Tab' && dialogRef.current) {
      const focusables = [...dialogRef.current.querySelectorAll<HTMLElement>('input:not([disabled]), button:not([disabled]), [tabindex]:not([tabindex="-1"])')]
      if (focusables.length === 0) return
      const first = focusables[0]!
      const last = focusables[focusables.length - 1]!
      const current = document.activeElement as HTMLElement | null
      if (event.shiftKey && (current === first || !dialogRef.current.contains(current))) {
        event.preventDefault()
        last.focus()
      } else if (!event.shiftKey && (current === last || !dialogRef.current.contains(current))) {
        event.preventDefault()
        first.focus()
      }
    } else if (event.key === 'Escape') {
      event.preventDefault()
      onClose()
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center bg-[var(--color-scrim)] p-4 pt-[12vh]" onMouseDown={(event) => event.target === event.currentTarget && onClose()}>
      <div ref={dialogRef} role="dialog" aria-modal="true" aria-label="Rechercher ou agir" onKeyDown={onKeyDown} className="w-full max-w-[660px] overflow-hidden rounded-card border border-line-strong bg-panel shadow-[var(--shadow-popover)]">
        <div className="flex h-[46px] items-center gap-2.5 border-b border-line px-3.5">
          <Icon name="search" size={16} className="text-ink-faint" />
          <input
            ref={input}
            type="text"
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-list"
            aria-activedescendant={active?.id}
            aria-label="Rechercher une page, une issue ou une action"
            placeholder="Chercher une action, une session, un worktree…"
            autoComplete="off"
            spellCheck={false}
            className="h-10 flex-1 bg-transparent text-sm text-ink outline-none placeholder:font-serif placeholder:text-[17px] placeholder:italic placeholder:text-ink-faint"
            value={query}
            onChange={(event) => {
              setQuery(event.target.value)
              setIndex(0)
            }}
          />
          <kbd aria-hidden="true">Esc</kbd>
        </div>
        <ul id="palette-list" role="listbox" className="max-h-[50vh] overflow-y-auto p-1.5">
          {items.length === 0 ? <li className="px-3 py-6 text-center font-serif text-[17px] italic text-ink-faint">Aucun résultat.</li> : null}
          {items.map((item, position) => {
            const heading = items[position - 1]?.kind !== item.kind ? GROUP_LABEL[item.kind] : null
            const selected = item === active
            return (
              <li key={item.id} role="presentation">
                {heading ? <p className="px-2.5 pb-0.5 pt-2 font-serif text-[13.5px] font-medium italic text-ink-faint">{heading}</p> : null}
                <button
                  type="button"
                  role="option"
                  id={item.id}
                  aria-selected={selected}
                  className={`flex h-[34px] w-full items-center gap-2.5 rounded-sm px-2.5 text-left text-[13.5px] ${selected ? 'bg-raised font-semibold text-ink' : 'text-ink-muted hover:bg-card hover:text-ink'}`}
                  onMouseEnter={() => setIndex(items.indexOf(item))}
                  onClick={() => pick(item)}
                >
                  <Icon name={item.icon} size={15} className={selected ? 'text-accent' : 'text-ink-faint'} />
                  <span className="min-w-0 flex-1 truncate">{item.label}</span>
                  <span className="font-mono text-[11px] text-ink-faint">{item.hint}</span>
                </button>
              </li>
            )
          })}
        </ul>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 border-t border-line bg-card px-3.5 py-2 text-xs text-ink-muted">
          <span>
            <kbd>↑</kbd> <kbd>↓</kbd> naviguer
          </span>
          <span>
            <kbd>↵</kbd> ouvrir
          </span>
          <span>
            <kbd>g</kbd> puis <kbd>b</kbd> Board · <kbd>i</kbd> Inbox · <kbd>h</kbd> Accueil
          </span>
          <span className="ml-auto text-ink-faint">
            <kbd>Ctrl Maj F</kbd> recherche plein texte
          </span>
        </div>
      </div>
    </div>
  )
}
