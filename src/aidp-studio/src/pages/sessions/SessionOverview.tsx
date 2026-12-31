import { Button } from '../../components/ui/Button'
import { Link } from '@tanstack/react-router'
import { useState, type ReactNode } from 'react'
import { downloadAuthUrl, sessionFileUrl } from '../../api/actions'
import { useAgentTools } from '../../api/f1queries'
import type { SessionElement } from '../../api/generated/SessionElement'
import { isMissing } from '../../api/http'
import { useSessionMcp, useToggleSessionMcp } from '../../api/mcpServers'
import { useProjects } from '../../api/queries'
import type { SessionInfo } from '../../api/types'
import { Icon, type IconName } from '../../components/ui/Icon'
import { selectProject } from '../../components/ProjectSelector'
import { TOUCH_LINK } from '../../components/ui/classes'
import { Switch } from '../../components/ui/Switch'
import { agentOfProvider } from '../../lib/agents'
import { mcpDeniedReason } from '../../lib/mcp'
import { providerName } from '../../lib/providerLabel'
import { IS_DESK } from '../../api/base'
import { openLocalFile, revealInExplorer } from '../../desk/native'
import { openLink } from './ElementPreview'
import { useCopy } from '../../lib/clipboard'
import { AgentInfo } from './SessionDetails'
import { sessionStateView } from './SessionStatus'
import { BackgroundPanel, SubagentsStatusPanel, type BackgroundRow, type SubagentControls, type SubagentRow } from './SubagentsStatusPanel'
import type { StreamState } from '../issue/stream'

const ROW = 'flex min-h-9 w-full items-center gap-2 px-3 py-1.5 text-left text-xs text-ink-soft pointer-coarse:min-h-11'
const BADGE = 'shrink-0 font-mono text-[11px] text-ink-faint uppercase'

/** A titled block of the overview. */
export function OverviewSection({ title, count, action, children }: { title: string; count?: number; action?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title} className="px-3 py-2">
      <h3 className="mb-1.5 flex items-center gap-2 text-xs font-medium text-accent">
        {title}
        {count === undefined ? null : <span className="tabular-nums text-ink-faint">{count}</span>}
        {action}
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
export function SubagentsSection({ subagents, background, sessionId, now, onSteer, onStop, onOpen }: { subagents: readonly SubagentRow[]; background: readonly BackgroundRow[]; sessionId: string; now: number; onOpen?: ((id: string) => void) | undefined } & SubagentControls) {
  return (
    <OverviewSection title="Sous-agents & tâches" count={subagents.length + background.length}>
      {subagents.length + background.length === 0 ? (
        <p className="text-xs text-ink-faint">Rien en cours</p>
      ) : (
        <div className="space-y-1 rounded-card bg-card py-1">
          <SubagentsStatusPanel rows={subagents} sessionId={sessionId} now={now} onSteer={onSteer} onStop={onStop} onOpen={onOpen} />
          <BackgroundPanel rows={background} />
        </div>
      )}
    </OverviewSection>
  )
}

/**
 * The hub switches of the session; without the hub, the MCP servers its agent reads from its folder, read only.
 * « Tout voir » opens the Atelier on that agent.
 */
export function McpSection({ provider, cwd, projectId, sessionId }: { provider: string; cwd: string | undefined; projectId: string | undefined; sessionId: string }) {
  const agent = agentOfProvider(provider)
  const projects = useProjects()
  const folder = cwd ?? projects.data?.find((project) => project.id === projectId)?.path
  const tools = useAgentTools(agent ? folder : undefined)
  const [open, setOpen] = useState<string | null>(null)
  const session = useSessionMcp(sessionId)
  const toggle = useToggleSessionMcp(sessionId)
  // Antigravity run directly takes no MCP server from AIDP.
  const hub = session.data?.hub && agent && agent !== 'agy' ? session.data : undefined
  /* Until the switches are read, the raw list could show as active what the hub keeps off. */
  const unread = Boolean(agent) && !session.data && !isMissing(session.error)
  const servers = (tools.data?.mcpServers ?? []).flatMap((server) => {
    const status = server.agents.find((entry) => entry.agent === agent)
    return status ? [{ ...server, status }] : []
  })
  const note = !agent ? `Serveurs MCP non lus pour ${providerName(provider)}` : tools.isError || (!folder && projects.isError) ? null : !folder && !projects.isPending ? 'Dossier de la session inconnu' : !tools.data ? 'Chargement…' : servers.length === 0 ? 'Aucun serveur configuré' : null
  return (
    <OverviewSection
      title="Serveurs MCP"
      {...(hub ? { count: hub.servers.length } : !unread && tools.data ? { count: servers.length } : {})}
      action={
        <Link to="/atelier" search={{ tab: 'mcp', ...(agent ? { agent } : {}) }} onClick={() => projectId && selectProject(projectId)} className={`${TOUCH_LINK} ml-auto font-normal text-ink-muted hover:text-accent`}>
          Tout voir →
        </Link>
      }
    >
      {session.isError && !isMissing(session.error) ? <p role="alert" className="text-xs text-err">Interrupteurs MCP illisibles : {session.error.message}</p> : null}
      {toggle.isError ? <p role="alert" className="text-xs text-err">Réglage non enregistré : {toggle.error.message}</p> : null}
      {hub ? (
        <ul className="rounded-card bg-card py-1">
          {hub.servers.map(({ name, active, denied }) => (
            <li key={name} className="flex items-center gap-2 px-3 text-xs">
              <span className="min-w-0 flex-1 py-1">
                <span className={`block truncate font-mono ${denied ? 'text-ink-faint' : 'text-ink-soft'}`}>{name}</span>
                {denied ? <span className="block text-[11px] text-warn">{mcpDeniedReason(name)}</span> : null}
              </span>
              <Switch
                label={`${name} pour cette session`}
                checked={toggle.isPending && toggle.variables.server === name ? toggle.variables.on : active}
                disabled={denied || toggle.isPending}
                onChange={(on) => toggle.mutate({ server: name, on, view: hub })}
              />
            </li>
          ))}
          {hub.servers.length === 0 ? <li className="px-3 py-1 text-xs text-ink-faint">Aucun serveur configuré</li> : null}
          {!hub.servers.some((server) => server.name === 'hub' && server.active) ? <li className="px-3 py-1 text-[11px] text-ink-faint">Hub coupé ou non déclaré : les MCP actifs sont branchés en direct, un changement s’applique à la prochaine reprise de la session.</li> : null}
        </ul>
      ) : unread ? (
        session.isError ? null : <p className="text-xs text-ink-faint">Chargement…</p>
      ) : tools.isError || (agent && !folder && projects.isError) ? (
        <p role="alert" className="text-xs text-err">Serveurs MCP illisibles : {(tools.error ?? projects.error)?.message}</p>
      ) : note ? (
        <p className="text-xs text-ink-faint">{note}</p>
      ) : (
        <ul className="rounded-card bg-card py-1">
          {servers.map(({ name, tools: names, status }) => (
            <li key={name}>
              <Button variant="bare" className={`${ROW} hover:bg-raised`} aria-expanded={open === name} onClick={() => setOpen(open === name ? null : name)}>
                <span aria-hidden="true" className={`size-1.5 shrink-0 rounded-full ${status.state === 'toFix' ? 'border border-warn' : 'bg-accent'}`} />
                <span className="min-w-0 flex-1 truncate font-mono">{name}</span>
                <span className={status.state === 'toFix' ? 'text-warn' : 'text-ink-faint'}>{status.state === 'toFix' ? 'à corriger' : names ? `${names.length} outils` : 'outils inconnus'}</span>
              </Button>
              {open === name ? (
                <div className="max-h-48 overflow-auto px-3 pb-2 pl-7 font-mono text-[11px] break-words text-ink-faint">
                  {status.reason ? <p className="text-warn">{status.reason}</p> : null}
                  <p>{names ? names.join(' · ') || 'Aucun outil' : 'Outils inconnus'}</p>
                </div>
              ) : null}
            </li>
          ))}
        </ul>
      )}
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

/** Quick actions of an element row: copy, download (images), open. */
function ElementActions({ element, sessionId, onOpen }: { element: SessionElement; sessionId?: string | undefined; onOpen: (element: SessionElement) => void }) {
  const { copied, copy } = useCopy()
  const open = () => (element.kind === 'web' ? openLink(element.target) : IS_DESK ? void openLocalFile(element.target).catch(() => undefined) : onOpen(element))
  return (
    <span className="flex shrink-0 items-center opacity-0 group-hover:opacity-100 focus-within:opacity-100 pointer-coarse:opacity-100">
      <Button variant="icon" size="sm" aria-label="Copier le chemin" title="Copier" onClick={() => copy(element.target)}>
        <Icon name={copied ? 'check' : 'copy'} size={14} />
      </Button>
      {element.kind !== 'web' && sessionId ? (
        <Button variant="icon" size="sm" aria-label="Télécharger" title="Télécharger" onClick={() => void downloadAuthUrl(sessionFileUrl(sessionId, element.target, { download: true }), element.name)}>
          <Icon name="download" size={14} />
        </Button>
      ) : null}
      {element.kind !== 'web' && IS_DESK ? (
        <Button variant="icon" size="sm" aria-label="Révéler" title="Révéler" onClick={() => void revealInExplorer(element.target).catch(() => undefined)}>
          <Icon name="file" size={14} />
        </Button>
      ) : null}
      <Button variant="icon" size="sm" aria-label="Ouvrir" title="Ouvrir" onClick={open}>
        <Icon name="external" size={14} />
      </Button>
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
          <Button
            variant="bare"
            key={item.id}
            aria-pressed={filter === item.id}
            onClick={() => setFilter(item.id)}
            className={`rounded-md bg-card px-2 py-0.5 text-xs pointer-coarse:min-h-11 ${filter === item.id ? 'text-accent' : 'text-ink-muted hover:text-ink'}`}
          >
            {item.label} <span className="tabular-nums text-ink-faint">{counts[item.id]}</span>
          </Button>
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
              <Button variant="bare" className={`${ROW} min-w-0 flex-1`} title={element.target} onClick={() => onOpen(element)}>
                <Icon name={KIND_ICON[element.kind]} size={14} className="shrink-0 text-ink-faint" />
                <span className="min-w-0 flex-1 truncate font-mono">{element.name}</span>
                <span className={BADGE}>{typeBadge(element)}</span>
              </Button>
              <ElementActions element={element} sessionId={sessionId} onOpen={onOpen} />
            </li>
          ))}
        </ul>
      )}
    </OverviewSection>
  )
}
