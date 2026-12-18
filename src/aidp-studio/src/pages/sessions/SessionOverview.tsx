import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState, type ReactNode } from 'react'
import { apiPut, downloadAuthUrl, sessionFileUrl } from '../../api/actions'
import { HERMES_CRON_KEY, useAutomations, useHermesCron } from '../../api/f1queries'
import type { SessionElement } from '../../api/generated/SessionElement'
import { queryKeys } from '../../api/queries'
import type { SessionInfo } from '../../api/types'
import { Icon, type IconName } from '../../components/ui/Icon'
import { providerName } from '../../lib/providerLabel'
import { IS_DESK } from '../../api/base'
import { openLocalFile, revealInExplorer } from '../../desk/native'
import { openLink, useCopy } from './ElementPreview'
import { AgentInfo } from './SessionDetails'
import { sessionStateView } from './SessionStatus'
import { BackgroundPanel, SubagentsStatusPanel, type BackgroundRow, type SubagentControls, type SubagentRow } from './SubagentsStatusPanel'
import type { StreamState } from '../issue/stream'

const ROW = 'flex min-h-9 w-full items-center gap-2 px-3 py-1.5 text-left text-xs text-ink-soft pointer-coarse:min-h-11'
const BADGE = 'shrink-0 font-mono text-[11px] text-ink-faint uppercase'

/** A titled block of the overview. */
export function OverviewSection({ title, count, children }: { title: string; count?: number; children: ReactNode }) {
  return (
    <section aria-label={title} className="px-3 py-2">
      <h3 className="mb-1.5 flex items-center gap-2 text-xs font-medium text-accent">
        {title}
        {count === undefined ? null : <span className="tabular-nums text-ink-faint">{count}</span>}
      </h3>
      {children}
    </section>
  )
}

/** Provider avatar, name, model and state of the main agent, with its full details one click away. */
export function AgentCard({ session, stream, busy }: { session: SessionInfo; stream: Pick<StreamState, 'model' | 'skills' | 'agents'>; busy: boolean }) {
  const provider = providerName(session.provider || 'claude')
  const model = stream.model ?? session.model ?? null
  const state = sessionStateView(session.status)
  return (
    <section aria-label="Agent" className="px-3 pt-4 pb-2">
      <div className="flex flex-col items-center gap-1 text-center">
        <span aria-hidden="true" className="grid size-14 place-items-center rounded-full bg-accent-soft font-sans text-2xl font-medium text-accent uppercase">
          {provider.slice(0, 1)}
        </span>
        <h2 className="m-0 text-lg font-semibold text-ink">{provider}</h2>
        <p className={`m-0 flex max-w-full items-center gap-1.5 text-xs ${state.cls}`}>
          <span aria-hidden="true" className={`size-1.5 shrink-0 rounded-full bg-current ${state.live ? 'animate-pulse' : ''}`} />
          <span className="min-w-0 truncate">{[model, busy ? 'au travail' : state.label.toLowerCase()].filter(Boolean).join(' · ')}</span>
        </p>
      </div>
      <div className="mt-2">
        <AgentInfo session={session} stream={stream} />
      </div>
    </section>
  )
}

/** Sub-agents and background tasks of the session (the same lists as the tray above the composer). */
export function SubagentsSection({ subagents, background, sessionId, now, onSteer, onStop }: { subagents: readonly SubagentRow[]; background: readonly BackgroundRow[]; sessionId: string; now: number } & SubagentControls) {
  return (
    <OverviewSection title="Sous-agents & tâches" count={subagents.length + background.length}>
      {subagents.length + background.length === 0 ? (
        <p className="text-xs text-ink-faint">Rien en cours</p>
      ) : (
        <div className="space-y-1 rounded-card bg-card py-1">
          <SubagentsStatusPanel rows={subagents} sessionId={sessionId} now={now} onSteer={onSteer} onStop={onStop} />
          <BackgroundPanel rows={background} />
        </div>
      )}
    </OverviewSection>
  )
}

function Switch({ checked, label, disabled, onChange }: { checked: boolean; label: string; disabled?: boolean; onChange: (next: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="grid h-9 w-11 shrink-0 place-items-center disabled:opacity-50 pointer-coarse:h-11"
    >
      <span aria-hidden="true" className={`relative block h-4 w-7 rounded-full transition-colors ${checked ? 'bg-accent' : 'bg-line-strong'}`}>
        <span className={`absolute top-0.5 size-3 rounded-full bg-card transition-all ${checked ? 'left-3.5' : 'left-0.5'}`} />
      </span>
    </button>
  )
}

/** AIDP automations with a switch each, then the Hermes cron jobs (paused or resumed through `hermes cron`). */
export function AutomationsSection() {
  const automations = useAutomations()
  const cron = useHermesCron()
  const queryClient = useQueryClient()
  const toggle = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) => apiPut(`/automations/${encodeURIComponent(id)}`, { enabled }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: queryKeys.automations }),
  })
  const toggleCron = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) => apiPut(`/hermes/cron/${encodeURIComponent(id)}`, { enabled }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: HERMES_CRON_KEY }),
  })
  const aidp = automations.data ?? []
  const hermes = cron.data ?? []
  return (
    <OverviewSection title="Automations" count={aidp.length + hermes.length}>
      {aidp.length + hermes.length === 0 ? (
        <p className="text-xs text-ink-faint">Aucune automation</p>
      ) : (
        <ul className="rounded-card bg-card py-1">
          {aidp.map((item) => (
            <li key={item.id} className={ROW}>
              <Icon name="clock" size={14} className="shrink-0 text-ink-faint" />
              <span className="min-w-0 flex-1 truncate" title={item.name}>{item.name}</span>
              <Switch checked={item.enabled} label={`${item.enabled ? 'Désactiver' : 'Activer'} ${item.name}`} disabled={toggle.isPending} onChange={(enabled) => toggle.mutate({ id: item.id, enabled })} />
            </li>
          ))}
          {hermes.map((job) => (
            <li key={job.id} className={ROW} title={job.schedule}>
              <Icon name="clock" size={14} className="shrink-0 text-ink-faint" />
              <span className="min-w-0 flex-1 truncate">{job.name}</span>
              <span className={`${BADGE} normal-case`}>Hermes · {job.enabled ? 'actif' : 'en pause'}</span>
              <Switch checked={job.enabled} label={`${job.enabled ? 'Mettre en pause' : 'Reprendre'} ${job.name}`} disabled={toggleCron.isPending} onChange={(enabled) => toggleCron.mutate({ id: job.id, enabled })} />
            </li>
          ))}
        </ul>
      )}
      {toggle.isError ? <p role="alert" className="mt-1 text-xs text-err">Modification impossible : {toggle.error.message}</p> : null}
      {toggleCron.isError ? <p role="alert" className="mt-1 text-xs text-err">Modification impossible : {toggleCron.error.message}</p> : null}
    </OverviewSection>
  )
}

type ElementFilter = 'all' | 'files' | 'web'
const FILTERS: readonly { id: ElementFilter; label: string }[] = [
  { id: 'all', label: 'Tout' },
  { id: 'files', label: 'Fichiers' },
  { id: 'web', label: 'Web' },
]
const KIND_ICON: Record<SessionElement['kind'], IconName> = { file: 'file', image: 'image', web: 'external', attachment: 'paperclip' }

const typeBadge = (element: SessionElement): string => {
  if (element.kind === 'web') return 'lien'
  const dot = element.name.lastIndexOf('.')
  return dot > 0 ? element.name.slice(dot + 1, dot + 6) : 'fichier'
}

/** Files, images, links and attachments of the session, filtered Tout / Fichiers / Web; a click opens the element. */
const ACTION = 'grid size-6 shrink-0 place-items-center rounded-sm text-ink-faint hover:text-ink pointer-coarse:size-11'

/** Quick actions of an element row: copy, download (images), open. */
function ElementActions({ element, sessionId, onOpen }: { element: SessionElement; sessionId?: string | undefined; onOpen: (element: SessionElement) => void }) {
  const { copied, copy } = useCopy()
  const open = () => (element.kind === 'web' ? openLink(element.target) : IS_DESK ? void openLocalFile(element.target).catch(() => undefined) : onOpen(element))
  return (
    <span className="flex shrink-0 items-center opacity-0 group-hover:opacity-100 focus-within:opacity-100 pointer-coarse:opacity-100">
      <button type="button" className={ACTION} aria-label="Copier le chemin" title="Copier" onClick={() => copy(element.target)}>
        <Icon name={copied ? 'check' : 'copy'} size={14} />
      </button>
      {element.kind !== 'web' && sessionId ? (
        <button type="button" className={ACTION} aria-label="Télécharger" title="Télécharger" onClick={() => void downloadAuthUrl(sessionFileUrl(sessionId, element.target, { download: true }), element.name)}>
          <Icon name="download" size={14} />
        </button>
      ) : null}
      {element.kind !== 'web' && IS_DESK ? (
        <button type="button" className={ACTION} aria-label="Révéler" title="Révéler" onClick={() => void revealInExplorer(element.target).catch(() => undefined)}>
          <Icon name="file" size={14} />
        </button>
      ) : null}
      <button type="button" className={ACTION} aria-label="Ouvrir" title="Ouvrir" onClick={open}>
        <Icon name="external" size={14} />
      </button>
    </span>
  )
}

export function ElementsSection({ elements, onOpen, sessionId }: { elements: readonly SessionElement[]; onOpen: (element: SessionElement) => void; sessionId?: string }) {
  const [filter, setFilter] = useState<ElementFilter>('all')
  const [query, setQuery] = useState('')
  const needle = query.trim().toLowerCase()
  const found = needle ? elements.filter((element) => `${element.name}\n${element.target}`.toLowerCase().includes(needle)) : elements
  const web = found.filter((element) => element.kind === 'web')
  const files = found.filter((element) => element.kind !== 'web')
  const shown = filter === 'web' ? web : filter === 'files' ? files : found
  const counts: Record<ElementFilter, number> = { all: found.length, files: files.length, web: web.length }
  return (
    <OverviewSection title="Éléments" count={elements.length}>
      <div role="group" aria-label="Filtrer les éléments" className="mb-1.5 flex flex-wrap gap-1.5">
        {FILTERS.map((item) => (
          <button
            key={item.id}
            type="button"
            aria-pressed={filter === item.id}
            onClick={() => setFilter(item.id)}
            className={`rounded-md bg-card px-2 py-0.5 text-xs pointer-coarse:min-h-11 ${filter === item.id ? 'text-accent' : 'text-ink-muted hover:text-ink'}`}
          >
            {item.label} <span className="tabular-nums text-ink-faint">{counts[item.id]}</span>
          </button>
        ))}
      </div>
      {elements.length > 0 ? (
        <input type="search" aria-label="Filtrer les éléments par nom" placeholder="Filtrer…" value={query} onChange={(event) => setQuery(event.target.value)} className="mb-1.5 w-full rounded-sm border border-line bg-card px-2 py-1 text-xs text-ink placeholder:text-ink-faint pointer-coarse:min-h-11" />
      ) : null}
      {shown.length === 0 ? (
        <p className="text-xs text-ink-faint">Rien</p>
      ) : (
        <ul className="rounded-card bg-card py-1">
          {shown.map((element) => (
            <li key={element.target} className="group flex items-center pr-1 hover:bg-raised">
              <button type="button" className={`${ROW} min-w-0 flex-1`} title={element.target} onClick={() => onOpen(element)}>
                <Icon name={KIND_ICON[element.kind]} size={14} className="shrink-0 text-ink-faint" />
                <span className="min-w-0 flex-1 truncate font-mono">{element.name}</span>
                <span className={BADGE}>{typeBadge(element)}</span>
              </button>
              <ElementActions element={element} sessionId={sessionId} onOpen={onOpen} />
            </li>
          ))}
        </ul>
      )}
    </OverviewSection>
  )
}
