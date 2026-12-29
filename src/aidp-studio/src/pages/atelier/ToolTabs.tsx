import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import type { AgentCommand } from '../../api/generated/AgentCommand'
import type { AgentKind } from '../../api/generated/AgentKind'
import type { AgentMcpServer } from '../../api/generated/AgentMcpServer'
import type { AgentSkill } from '../../api/generated/AgentSkill'
import { useSaveMcpHubDefaults } from '../../api/mcpServers'
import type { McpHubView } from '../../api/generated/McpHubView'
import { useCurrentProject } from '../../components/ProjectSelector'
import { Button } from '../../components/ui/Button'
import { Switch } from '../../components/ui/Switch'
import { AGENT_KINDS, AGENT_LABELS } from '../../lib/agents'
import { useCopy } from '../../lib/clipboard'
import { NEW_SESSION_DRAFT } from '../sessions/newSession'
import { clearComposerDraft, queueComposerDraft } from '../unity/unityConsole'
import { DETAIL, HEAD, OPENER, ROW, TABLE, TAG } from './table'

const MCP_COLUMNS = 'lg:grid-cols-[minmax(10rem,1.6fr)_repeat(3,minmax(6rem,1fr))_4rem_6rem]'
const SKILL_COLUMNS = 'lg:grid-cols-[minmax(10rem,.8fr)_minmax(0,2fr)_12rem_6rem]'
const COMMAND_COLUMNS = 'lg:grid-cols-[minmax(12rem,.8fr)_minmax(0,2fr)_6rem]'
const EMPTY = 'px-3 py-3 text-xs text-ink-faint'

function Status({ server, agent }: { server: AgentMcpServer; agent: AgentKind }) {
  const state = server.agents.find((entry) => entry.agent === agent)?.state
  return (
    <span className={`flex items-center gap-1.5 ${state === 'toFix' ? 'text-warn' : state ? '' : 'text-ink-faint'}`}>
      <span className="text-ink-faint lg:hidden">{AGENT_LABELS[agent]} :</span>
      {state ? <span aria-hidden="true" className={`size-1.5 shrink-0 rounded-full ${state === 'toFix' ? 'border border-warn' : 'bg-accent'}`} /> : null}
      {state === 'toFix' ? 'à corriger' : state ? 'actif' : '—'}
    </span>
  )
}

export function McpTable({ servers, hub }: { servers: readonly AgentMcpServer[]; hub: McpHubView | undefined }) {
  const [open, setOpen] = useState<string | null>(null)
  const save = useSaveMcpHubDefaults()
  const active = save.isPending ? save.variables : (hub?.servers.filter((server) => server.active).map((server) => server.name) ?? [])
  const toggle = (name: string, on: boolean) => save.mutate(on ? [...active, name] : active.filter((other) => other !== name))
  return (
    <div className={TABLE}>
      {save.isError ? <p role="alert" className="px-3 py-2 text-xs text-err">Réglage par défaut non enregistré : {save.error.message}</p> : null}
      <div className={`${HEAD} ${MCP_COLUMNS}`}>
        <span>Serveur</span>
        {AGENT_KINDS.map((agent) => <span key={agent}>{AGENT_LABELS[agent]}</span>)}
        <span>Outils</span>
        <span>Par défaut</span>
      </div>
      {servers.length === 0 ? <p className={EMPTY}>Aucun serveur MCP pour ce filtre.</p> : null}
      {servers.map((server) => (
        <div key={server.name}>
          <div className={`${ROW} ${MCP_COLUMNS} hover:bg-card`}>
            <Button variant="bare" className={OPENER} aria-expanded={open === server.name} onClick={() => setOpen(open === server.name ? null : server.name)}>
              <b className="font-mono">{server.name}</b> <span className={TAG}>{server.transport === 'http' ? 'HTTP' : 'stdio'}</span>
            </Button>
            {AGENT_KINDS.map((agent) => <Status key={agent} server={server} agent={agent} />)}
            <span className="text-ink-faint tabular-nums" title={server.tools ? undefined : 'Outils inconnus'}>
              {server.tools?.length ?? '?'}
              <span className="lg:hidden"> outils</span>
            </span>
            {hub?.servers.some((entry) => entry.name === server.name) ? (
              <span className="relative z-10 ml-auto flex items-center gap-1 lg:ml-0">
                <span className="text-ink-faint lg:hidden">actif par défaut</span>
                <Switch label={`${server.name} actif par défaut`} checked={active.includes(server.name)} disabled={save.isPending} onChange={(on) => toggle(server.name, on)} />
              </span>
            ) : (
              <span className="text-ink-faint" title="Non servi par le hub">—</span>
            )}
          </div>
          {open === server.name ? (
            <div className={DETAIL}>
              <p className="font-mono">{server.target}</p>
              {server.agents.map((entry) => (entry.reason ? <p key={entry.agent} className="text-warn">{AGENT_LABELS[entry.agent]} : {entry.reason}</p> : null))}
              <p className="max-h-48 overflow-auto font-mono text-ink-faint">{server.tools ? server.tools.join(' · ') || 'Aucun outil' : 'Outils inconnus'}</p>
            </div>
          ) : null}
        </div>
      ))}
    </div>
  )
}

export function SkillTable({ skills }: { skills: readonly AgentSkill[] }) {
  const [open, setOpen] = useState<string | null>(null)
  const navigate = useNavigate()
  const project = useCurrentProject()
  const use = (name: string) => {
    // A slash command only counts at the start of the message: a pending draft is replaced.
    clearComposerDraft(NEW_SESSION_DRAFT)
    queueComposerDraft(NEW_SESSION_DRAFT, `/${name} `)
    void navigate({ to: '/sessions/new', search: project ? { project } : {} })
  }
  return (
    <div className={TABLE}>
      <div className={`${HEAD} ${SKILL_COLUMNS}`}>
        <span>Skill</span>
        <span>Quand l’agent l’utilise</span>
        <span>Agents</span>
      </div>
      {skills.length === 0 ? <p className={EMPTY}>Aucun skill pour ce filtre.</p> : null}
      {skills.map((skill) => (
        <div key={skill.name}>
          <div className={`${ROW} ${SKILL_COLUMNS} hover:bg-card`}>
            <Button variant="bare" className={`${OPENER} font-mono font-bold`} aria-expanded={open === skill.name} onClick={() => setOpen(open === skill.name ? null : skill.name)}>
              {skill.name}
            </Button>
            <span className="min-w-0 basis-full text-ink-muted lg:basis-auto lg:truncate">{skill.description}</span>
            <span className="flex flex-wrap gap-1">{skill.agents.map((agent) => <span key={agent} className={TAG}>{AGENT_LABELS[agent]}</span>)}</span>
            <Button className="relative z-10 ml-auto" aria-label={`Utiliser ${skill.name}`} onClick={() => use(skill.name)}>Utiliser</Button>
          </div>
          {open === skill.name ? <div className={DETAIL}>{skill.description ?? 'Pas de description'}</div> : null}
        </div>
      ))}
    </div>
  )
}

function CommandRow({ command }: { command: AgentCommand }) {
  const { copied, copy } = useCopy()
  return (
    <div className={`${ROW} ${COMMAND_COLUMNS}`}>
      <b className="min-w-0 basis-full truncate font-mono lg:basis-auto">/{command.name}</b>
      <span className="min-w-0 basis-full text-ink-muted lg:basis-auto lg:truncate" title={command.description}>{command.description}</span>
      <Button className="ml-auto" aria-label={`Copier /${command.name}`} onClick={() => copy(`/${command.name}`)}>{copied ? 'Copié' : 'Copier'}</Button>
    </div>
  )
}

export function CommandTable({ commands }: { commands: readonly AgentCommand[] }) {
  return (
    <div className={TABLE}>
      <div className={`${HEAD} ${COMMAND_COLUMNS}`}>
        <span>Commande</span>
        <span>Description</span>
      </div>
      {commands.length === 0 ? <p className={EMPTY}>Aucune commande.</p> : null}
      {commands.map((command) => <CommandRow key={command.name} command={command} />)}
    </div>
  )
}
