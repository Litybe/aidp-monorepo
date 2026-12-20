import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useDeferredValue, useEffect, useRef, useState } from 'react'
import type { SessionSearchGroup } from '../../api/generated/SessionSearchGroup'
import type { SessionSearchRole } from '../../api/generated/SessionSearchRole'
import { isNotFound } from '../../api/actions'
import { resumeProviderSession, terminalKeys, useDaemonTerminals } from '../../api/terminals'
import { Icon } from '../../components/ui/Icon'
import { BUTTON } from '../../components/ui/classes'

const CHIP = 'inline-flex h-[26px] items-center gap-1.5 rounded-sm border border-line bg-card px-2.5 text-xs text-ink-muted hover:border-line-strong hover:text-ink'
const CHIP_ACTIVE = 'inline-flex h-[26px] items-center gap-1.5 rounded-sm border border-accent bg-accent-soft px-2.5 text-xs text-ink'
import { useTicker } from '../../realtime/context'
import { openSessionInWorkspace } from '../sessions/sessionMeta'
import {
  DEFAULT_SEARCH_FILTERS,
  ROLE_LABEL,
  formatHitTimestamp,
  formatSearchDate,
  splitHighlightSegments,
  type SearchFilters,
} from './searchModel'
import { useSessionSearch } from './searchQueries'

const PERIOD_OPTIONS: readonly { days: number | null; label: string }[] = [
  { days: 1, label: 'Aujourd’hui' },
  { days: 7, label: '7 jours' },
  { days: 30, label: '30 jours' },
  { days: null, label: 'Tout' },
]

function StatusGlyph({ status }: { status: string }) {
  if (status === 'failed' || status === 'cancelled' || status === 'orphaned' || status === 'exited') {
    return <Icon name="x" size={12} className="text-err" />
  }
  if (status === 'running' || status === 'starting' || status === 'queued' || status === 'waiting_user') {
    return <span aria-hidden="true" className="size-2 shrink-0 rounded-full bg-accent" />
  }
  if (status === 'idle') return <span aria-hidden="true" className="size-2 shrink-0 rounded-full bg-ink-faint" />
  return <Icon name="check" size={12} className="text-ok" />
}

function toggleValue<T>(list: readonly T[], value: T): T[] {
  return list.includes(value) ? list.filter((item) => item !== value) : [...list, value]
}

export default function SearchPage() {
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const inputRef = useRef<HTMLInputElement>(null)
  const nowMs = useTicker((now) => now)
  const daemonTerminals = useDaemonTerminals().data ?? []

  const initialQuery = typeof window !== 'undefined' ? new URLSearchParams(window.location.search).get('q') ?? '' : ''
  const [filters, setFilters] = useState<SearchFilters>(() => ({ ...DEFAULT_SEARCH_FILTERS, q: initialQuery }))
  const [filtersOpen, setFiltersOpen] = useState(false)
  const deferredQ = useDeferredValue(filters.q)
  const activeFilters: SearchFilters = { ...filters, q: deferredQ }
  const search = useSessionSearch(activeFilters)
  const data = search.data

  useEffect(() => {
    inputRef.current?.focus()
  }, [])

  const resume = useMutation({
    retry: false,
    mutationFn: async (group: SessionSearchGroup) => {
      const live = daemonTerminals.find((t) => t.alive && (t.providerSessionId === group.sessionId || t.claudeSessionId === group.sessionId))
      if (live) return live
      return resumeProviderSession({
        id: group.sessionId,
        provider: group.provider,
        cwd: group.cwd,
        firstPrompt: group.title,
        modified: group.modified,
      })
    },
    onSuccess: (term) => {
      void queryClient.invalidateQueries({ queryKey: terminalKeys.all })
      openSessionInWorkspace(`term:${term.id}`)
      void navigate({ to: '/sessions' })
    },
  })

  const openGroup = (group: SessionSearchGroup) => {
    if (group.daemonId) {
      openSessionInWorkspace(group.daemonId)
      void navigate({ to: '/sessions' })
      return
    }
    resume.mutate(group)
  }

  const hasQuery = deferredQ.trim().length > 0
  const providers = data?.facets.providers ?? []
  const projects = data?.facets.projects ?? []
  const roles = data?.facets.roles ?? []

  return (
    <div className="grid min-h-0 flex-1 grid-cols-1 overflow-hidden lg:grid-cols-[minmax(0,1fr)_270px]">
      <div className="flex min-h-0 min-w-0 flex-col overflow-hidden">
        <div className="mx-5 mt-3.5 mb-2 flex h-11 shrink-0 items-center gap-2.5 rounded-card border border-accent bg-card px-3.5">
          <Icon name="search" size={16} className="text-ink-faint" />
          <input
            ref={inputRef}
            type="search"
            aria-label="Rechercher dans l’historique des sessions"
            placeholder="Rechercher un message, une commande, un fichier, une erreur…"
            autoComplete="off"
            spellCheck={false}
            className="min-w-0 flex-1 bg-transparent text-[15px] text-ink outline-none placeholder:text-ink-faint"
            value={filters.q}
            onChange={(e) => setFilters((prev) => ({ ...prev, q: e.target.value, offset: 0 }))}
          />
          {hasQuery && data ? (
            <span className="hidden shrink-0 text-[12.5px] text-ink-faint sm:inline">
              {data.totalHits} {data.totalHits > 1 ? 'résultats' : 'résultat'} dans {data.totalSessions} {data.totalSessions > 1 ? 'sessions' : 'session'}
            </span>
          ) : null}
          <kbd aria-hidden="true" className="hidden sm:inline-block">Ctrl Maj F</kbd>
        </div>

        <div className="flex flex-wrap items-center gap-2 border-b border-line px-5 pb-2.5">
          <button
            type="button"
            aria-expanded={filtersOpen}
            onClick={() => setFiltersOpen((v) => !v)}
            className={filters.providers.length > 0 ? CHIP_ACTIVE : CHIP}
          >
            Fournisseur <b>{filters.providers.length > 0 ? filters.providers.join(', ') : 'Tous'}</b>
          </button>
          <button
            type="button"
            aria-expanded={filtersOpen}
            onClick={() => setFiltersOpen((v) => !v)}
            className={filters.projects.length > 0 ? CHIP_ACTIVE : CHIP}
          >
            Projet <b>{filters.projects.length > 0 ? filters.projects.join(', ') : 'Tous'}</b>
          </button>
          <button
            type="button"
            className={filters.days !== null ? CHIP_ACTIVE : CHIP}
            onClick={() =>
              setFilters((prev) => {
                const next = prev.days === null ? 30 : prev.days === 30 ? 7 : prev.days === 7 ? 1 : null
                return { ...prev, days: next, offset: 0 }
              })
            }
          >
            Date <b>{PERIOD_OPTIONS.find((p) => p.days === filters.days)?.label ?? 'Tout'}</b>
          </button>
          <button
            type="button"
            aria-expanded={filtersOpen}
            onClick={() => setFiltersOpen((v) => !v)}
            className={filters.roles.length > 0 ? CHIP_ACTIVE : CHIP}
          >
            Rôle <b>{filters.roles.length > 0 ? filters.roles.map((r) => ROLE_LABEL[r]).join(', ') : 'Tous'}</b>
          </button>
          <span className="ml-auto text-xs text-ink-faint">
            {data?.truncated ? 'Scan borné · ' : ''}Tri : récence
          </span>
        </div>

        {filtersOpen ? (
          <div className="grid grid-cols-1 gap-3 border-b border-line bg-panel px-5 py-3 sm:grid-cols-2 lg:hidden" aria-label="Filtres mobiles">
            <div>
              <h4 className="mb-1 text-[12.5px] font-semibold text-ink">Fournisseur</h4>
              <div className="flex flex-wrap gap-1.5">
                {providers.length === 0 ? (
                  <span className="text-xs text-ink-faint">Aucun fournisseur</span>
                ) : (
                  providers.map((facet) => {
                    const on = filters.providers.includes(facet.key.toLowerCase())
                    return (
                      <button
                        key={facet.key}
                        type="button"
                        aria-pressed={on}
                        onClick={() => setFilters((prev) => ({ ...prev, providers: toggleValue(prev.providers, facet.key.toLowerCase()), offset: 0 }))}
                        className={on ? CHIP_ACTIVE : CHIP}
                      >
                        <span className="capitalize">{facet.label}</span> ({facet.count})
                      </button>
                    )
                  })
                )}
              </div>
            </div>
            <div>
              <h4 className="mb-1 text-[12.5px] font-semibold text-ink">Projet</h4>
              <div className="flex flex-wrap gap-1.5">
                {projects.length === 0 ? (
                  <span className="text-xs text-ink-faint">Aucun projet</span>
                ) : (
                  projects.map((facet) => {
                    const on = filters.projects.includes(facet.key.toLowerCase())
                    return (
                      <button
                        key={facet.key}
                        type="button"
                        aria-pressed={on}
                        onClick={() => setFilters((prev) => ({ ...prev, projects: toggleValue(prev.projects, facet.key.toLowerCase()), offset: 0 }))}
                        className={on ? CHIP_ACTIVE : CHIP}
                      >
                        {facet.label} ({facet.count})
                      </button>
                    )
                  })
                )}
              </div>
            </div>
            <div>
              <h4 className="mb-1 text-[12.5px] font-semibold text-ink">Type</h4>
              <div className="flex flex-wrap gap-1.5">
                {roles.map((facet) => {
                  const role = facet.key as SessionSearchRole
                  const on = filters.roles.includes(role)
                  return (
                    <button
                      key={facet.key}
                      type="button"
                      aria-pressed={on}
                      onClick={() => setFilters((prev) => ({ ...prev, roles: toggleValue(prev.roles, role), offset: 0 }))}
                      className={on ? CHIP_ACTIVE : CHIP}
                    >
                      {facet.label} ({facet.count})
                    </button>
                  )
                })}
              </div>
            </div>
          </div>
        ) : null}

        <div className="flex-1 space-y-3.5 overflow-y-auto px-5 py-3">
          {!hasQuery ? (
            <div className="rounded-card border border-line bg-panel px-4 py-6 text-center">
              <p className="text-[17px] font-medium text-ink">Recherche plein texte des sessions</p>
              <p className="mt-1 text-xs text-ink-faint">
                Saisissez un ou plusieurs mots-clés pour fouiller les messages, réponses d’agents et sorties d’outils.
              </p>
            </div>
          ) : search.isError ? (
            <div className="flex items-center justify-between rounded-card border border-err/40 bg-panel px-4 py-3 text-xs text-err">
              <span>
                {isNotFound(search.error)
                  ? 'Recherche indisponible : daemon à mettre à jour'
                  : `Impossible d’interroger l’historique : ${(search.error as Error).message}`}
              </span>
              <button type="button" className={BUTTON} onClick={() => void search.refetch()}>
                Réessayer
              </button>
            </div>
          ) : search.isLoading && !data ? (
            <p className="py-6 text-center text-xs text-ink-faint">Recherche en cours…</p>
          ) : data && data.groups.length === 0 ? (
            <div className="rounded-card border border-line bg-panel px-4 py-6 text-center">
              <p className="text-sm text-ink">Aucun résultat pour « {deferredQ.trim()} ».</p>
              <p className="mt-1 text-xs text-ink-faint">Essayez d’autres mots-clés ou élargissez les filtres de période et de fournisseur.</p>
            </div>
          ) : data ? (
            <>
              {data.groups.map((group) => (
                <section key={`${group.provider}:${group.sessionId}`} className="space-y-0.5">
                  <header className="flex min-h-[30px] items-center gap-2">
                    <StatusGlyph status={group.status} />
                    <button
                      type="button"
                      onClick={() => openGroup(group)}
                      className="truncate text-left text-sm font-semibold text-ink hover:text-accent"
                    >
                      {group.title}
                    </button>
                    <span className="shrink-0 text-xs text-ink-faint">
                      {group.provider}
                      {group.model ? ` · ${group.model}` : ''}
                    </span>
                    <span className="ml-auto shrink-0 font-mono text-[11.5px] text-ink-faint">
                      {formatSearchDate(group.modified, nowMs)} · {group.messageCount} messages
                    </span>
                  </header>
                  <div className="space-y-0.5">
                    {group.hits.map((hit, idx) => (
                      <button
                        key={`${group.sessionId}:${idx}`}
                        type="button"
                        onClick={() => openGroup(group)}
                        className="grid w-full grid-cols-[48px_minmax(0,1fr)_auto] items-baseline gap-2.5 rounded-sm px-2 py-1.5 text-left hover:bg-card"
                      >
                        <span className="font-mono text-[11px] text-ink-faint">{ROLE_LABEL[hit.role]}</span>
                        <span className="line-clamp-2 text-[13.5px] leading-snug text-ink-muted">
                          {splitHighlightSegments(hit.excerpt, deferredQ).map((seg, i) =>
                            seg.hit ? (
                              <mark
                                key={i}
                                className="rounded-xs bg-accent-soft px-0.5 text-ink underline decoration-accent underline-offset-2"
                              >
                                {seg.text}
                              </mark>
                            ) : (
                              <span key={i}>{seg.text}</span>
                            ),
                          )}
                        </span>
                        <span className="font-mono text-[11px] text-ink-faint">
                          {formatHitTimestamp(hit.timestampMs, nowMs)}
                        </span>
                      </button>
                    ))}
                  </div>
                </section>
              ))}
              {filters.offset > 0 || data.nextOffset !== null ? (
                <div className="flex items-center justify-between border-t border-line pt-3">
                  <button
                    type="button"
                    className={BUTTON}
                    disabled={filters.offset === 0}
                    onClick={() => setFilters((prev) => ({ ...prev, offset: Math.max(0, prev.offset - prev.limit) }))}
                  >
                    Précédent
                  </button>
                  <span className="font-mono text-xs text-ink-faint">
                    {filters.offset + 1}–{Math.min(filters.offset + data.groups.length, data.totalSessions)} / {data.totalSessions}
                  </span>
                  <button
                    type="button"
                    className={BUTTON}
                    disabled={data.nextOffset === null}
                    onClick={() => setFilters((prev) => ({ ...prev, offset: data.nextOffset ?? prev.offset }))}
                  >
                    Suivant
                  </button>
                </div>
              ) : null}
            </>
          ) : null}
        </div>
      </div>

      <aside
        aria-label="Filtres de recherche"
        className="hidden flex-col gap-4 overflow-y-auto border-l border-line bg-panel p-3.5 lg:flex"
      >
        <section>
          <h4 className="mb-1 flex h-6 items-center border-b border-line text-[12.5px] font-semibold text-ink">Fournisseur</h4>
          {providers.length === 0 ? (
            <p className="py-1 text-xs text-ink-faint">Aucun fournisseur</p>
          ) : (
            providers.map((facet) => {
              const on = filters.providers.includes(facet.key.toLowerCase())
              return (
                <button
                  key={facet.key}
                  type="button"
                  aria-pressed={on}
                  onClick={() => setFilters((prev) => ({ ...prev, providers: toggleValue(prev.providers, facet.key.toLowerCase()), offset: 0 }))}
                  className={`flex h-7 w-full items-center gap-2 rounded-sm px-1 text-left text-[13px] ${on ? 'text-ink' : 'text-ink-muted hover:text-ink'}`}
                >
                  <span
                    className={`grid size-3.5 shrink-0 place-items-center rounded-xs border-[1.5px] ${
                      on ? 'border-accent bg-accent text-on-accent' : 'border-line-strong'
                    }`}
                  >
                    {on ? <Icon name="check" size={10} /> : null}
                  </span>
                  <span className="truncate capitalize">{facet.label}</span>
                  <span className="ml-auto font-mono text-xs text-ink-faint">{facet.count}</span>
                </button>
              )
            })
          )}
        </section>

        <section>
          <h4 className="mb-1 flex h-6 items-center border-b border-line text-[12.5px] font-semibold text-ink">Projet</h4>
          {projects.length === 0 ? (
            <p className="py-1 text-xs text-ink-faint">Aucun projet</p>
          ) : (
            projects.map((facet) => {
              const on = filters.projects.includes(facet.key.toLowerCase())
              return (
                <button
                  key={facet.key}
                  type="button"
                  aria-pressed={on}
                  onClick={() => setFilters((prev) => ({ ...prev, projects: toggleValue(prev.projects, facet.key.toLowerCase()), offset: 0 }))}
                  className={`flex h-7 w-full items-center gap-2 rounded-sm px-1 text-left text-[13px] ${on ? 'text-ink' : 'text-ink-muted hover:text-ink'}`}
                >
                  <span
                    className={`grid size-3.5 shrink-0 place-items-center rounded-xs border-[1.5px] ${
                      on ? 'border-accent bg-accent text-on-accent' : 'border-line-strong'
                    }`}
                  >
                    {on ? <Icon name="check" size={10} /> : null}
                  </span>
                  <span className="truncate">{facet.label}</span>
                  <span className="ml-auto font-mono text-xs text-ink-faint">{facet.count}</span>
                </button>
              )
            })
          )}
        </section>

        <section>
          <h4 className="mb-1 flex h-6 items-center border-b border-line text-[12.5px] font-semibold text-ink">Période</h4>
          {PERIOD_OPTIONS.map((opt) => {
            const on = filters.days === opt.days
            return (
              <button
                key={opt.label}
                type="button"
                aria-pressed={on}
                onClick={() => setFilters((prev) => ({ ...prev, days: opt.days, offset: 0 }))}
                className={`flex h-7 w-full items-center gap-2 rounded-sm px-1 text-left text-[13px] ${on ? 'text-ink' : 'text-ink-muted hover:text-ink'}`}
              >
                <span
                  className={`grid size-3.5 shrink-0 place-items-center rounded-xs border-[1.5px] ${
                    on ? 'border-accent bg-accent text-on-accent' : 'border-line-strong'
                  }`}
                >
                  {on ? <Icon name="check" size={10} /> : null}
                </span>
                <span className="truncate">{opt.label}</span>
              </button>
            )
          })}
        </section>

        <section>
          <h4 className="mb-1 flex h-6 items-center border-b border-line text-[12.5px] font-semibold text-ink">Type</h4>
          {roles.map((facet) => {
            const role = facet.key as SessionSearchRole
            const on = filters.roles.includes(role)
            return (
              <button
                key={facet.key}
                type="button"
                aria-pressed={on}
                onClick={() => setFilters((prev) => ({ ...prev, roles: toggleValue(prev.roles, role), offset: 0 }))}
                className={`flex h-7 w-full items-center gap-2 rounded-sm px-1 text-left text-[13px] ${on ? 'text-ink' : 'text-ink-muted hover:text-ink'}`}
              >
                <span
                  className={`grid size-3.5 shrink-0 place-items-center rounded-xs border-[1.5px] ${
                    on ? 'border-accent bg-accent text-on-accent' : 'border-line-strong'
                  }`}
                >
                  {on ? <Icon name="check" size={10} /> : null}
                </span>
                <span className="truncate">{facet.label}</span>
                <span className="ml-auto font-mono text-xs text-ink-faint">{facet.count}</span>
              </button>
            )
          })}
        </section>
      </aside>
    </div>
  )
}
