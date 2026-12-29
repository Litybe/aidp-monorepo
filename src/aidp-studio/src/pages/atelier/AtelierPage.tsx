import { useNavigate, useSearch } from '@tanstack/react-router'
import { useState } from 'react'
import { useAgentTools, useAutomations, useHermesCron } from '../../api/f1queries'
import type { AgentKind } from '../../api/generated/AgentKind'
import type { Automation } from '../../api/generated/Automation'
import { isMissing } from '../../api/http'
import { useMcpHubDefaults } from '../../api/mcpServers'
import { useProjects } from '../../api/queries'
import { useCurrentProject } from '../../components/ProjectSelector'
import { Button } from '../../components/ui/Button'
import { TextInput } from '../../components/ui/Fields'
import { PageHeader } from '../../components/ui/PageHeader'
import { Segmented } from '../../components/ui/Segmented'
import { Skeleton } from '../../components/ui/Skeleton'
import { TabPanel, Tabs } from '../../components/ui/Tabs'
import { AGENT_KINDS, AGENT_LABELS } from '../../lib/agents'
import { AutomationDrawer } from './AutomationDrawer'
import { scheduleLabel, triggerLabel } from './automationForm'
import { ScheduledTable } from './ScheduledTable'
import { McpWorkflows } from './McpWorkflows'
import type { AtelierSearch, AtelierTab } from './search'
import { CommandTable, McpTable, SkillTable } from './ToolTabs'

const FILTERS: readonly (readonly [AgentKind | 'all', string])[] = [['all', 'Tous les agents'], ...AGENT_KINDS.map((agent) => [agent, AGENT_LABELS[agent]] as const)]

const Failure = ({ what, error }: { what: string; error: Error }) => <p role="alert" className="text-xs text-err">{what} : {error.message}</p>

/** `/atelier`: what the agents can use from the selected project, and the scheduled tasks. */
export default function AtelierPage() {
  const { tab = 'mcp', agent } = useSearch({ strict: false }) as AtelierSearch
  const navigate = useNavigate()
  const projects = useProjects()
  const current = useCurrentProject()
  const cwd = projects.data?.find((project) => project.id === current)?.path
  const tools = useAgentTools(cwd)
  const hub = useMcpHubDefaults()
  const automations = useAutomations()
  const cron = useHermesCron()
  const [query, setQuery] = useState('')
  /** `null`: a new task; undefined: the drawer is closed. */
  const [edited, setEdited] = useState<Automation | null | undefined>(undefined)

  const go = (next: AtelierSearch) => void navigate({ to: '/atelier', search: next, replace: true })
  const needle = query.trim().toLowerCase()
  const match = (...texts: (string | undefined)[]) => texts.join(' ').toLowerCase().includes(needle)
  const data = tools.data
  const count = (value: number | undefined) => (value === undefined ? {} : { count: value })
  const tabs: { id: AtelierTab; label: string; count?: number }[] = [
    { id: 'mcp', label: 'Serveurs MCP', ...count(data?.mcpServers.length) },
    { id: 'skills', label: 'Skills', ...count(data?.skills.length) },
    { id: 'commands', label: 'Commandes', ...count(data?.commands.length) },
    { id: 'tasks', label: 'Tâches planifiées', ...count(automations.data && cron.data ? automations.data.length + cron.data.length : undefined) },
  ]

  const toolsBody = () => {
    if (projects.isError) return <Failure what="Projets illisibles" error={projects.error} />
    if (tools.isError) return <Failure what="Outils des agents illisibles" error={tools.error} />
    if (!data) return projects.isPending || cwd ? <Skeleton label="Lecture des outils…" /> : <p className="text-xs text-ink-faint">{projects.data?.length ? 'Choisissez un projet.' : 'Aucun projet enregistré.'}</p>
    if (tab === 'mcp') {
      const unread = (hub.data?.servers ?? []).filter((entry) => !data.mcpServers.some((server) => server.name === entry.name))
      const servers = [...data.mcpServers, ...unread.map(({ name, transport }) => ({ name, transport, target: '', agents: [] }))]
      return (
        <div className="space-y-3">
          {hub.isError && !isMissing(hub.error) ? <Failure what="Réglages par défaut illisibles" error={hub.error} /> : null}
          <McpTable hub={hub.data} servers={servers.filter((server) => match(server.name, server.target) && (!agent || server.agents.some((entry) => entry.agent === agent)))} />
          <McpWorkflows servers={hub.data?.servers.map((server) => server.name) ?? []} match={match} />
        </div>
      )
    }
    if (tab === 'skills') return <SkillTable skills={data.skills.filter((skill) => match(skill.name, skill.description) && (!agent || skill.agents.includes(agent)))} />
    return <CommandTable commands={data.commands.filter((command) => match(command.name, command.description))} />
  }

  const tasksBody = () => {
    const shown = (automations.data ?? []).filter((item) => match(item.name, triggerLabel(item.trigger), 'AIDP'))
    const jobs = (cron.data ?? []).filter((job) => match(job.name, job.schedule, scheduleLabel(job.schedule), 'Hermes'))
    const loading = automations.isPending || cron.isPending
    return (
      <div className="space-y-2">
        {automations.isError ? <Failure what="Automations AIDP illisibles" error={automations.error} /> : null}
        {cron.isError ? <Failure what="Crons Hermes illisibles" error={cron.error} /> : null}
        {loading ? <Skeleton label="Lecture des tâches…" /> : null}
        {shown.length + jobs.length > 0 ? <ScheduledTable automations={shown} jobs={jobs} onEdit={setEdited} /> : null}
        {!loading && automations.isSuccess && cron.isSuccess && shown.length + jobs.length === 0 ? <p className="text-xs text-ink-faint">Aucune tâche planifiée.</p> : null}
      </div>
    )
  }

  return (
    <div className="space-y-3">
      <PageHeader title="Atelier" />
      <Tabs
        tabs={tabs}
        selected={tab}
        onSelect={(id) => {
          setQuery('')
          go({ tab: id, ...(agent ? { agent } : {}) })
        }}
        label="Sections de l’Atelier"
        look="underline"
        idPrefix="atelier"
      />
      <div className="flex flex-wrap items-center gap-2">
        <TextInput type="search" aria-label="Filtrer" placeholder="Filtrer…" className="w-full sm:w-60" value={query} onChange={(event) => setQuery(event.target.value)} />
        {tab === 'mcp' || tab === 'skills' ? (
          <Segmented label="Agent" className="max-w-full flex-wrap [&>button]:flex-auto [&>button]:whitespace-nowrap" choices={FILTERS} value={agent ?? 'all'} onChange={(value) => go({ tab, ...(value === 'all' ? {} : { agent: value }) })} />
        ) : null}
        {tab === 'tasks' ? (
          <Button variant="primary" className="ml-auto" onClick={() => setEdited(null)}>+ Nouvelle tâche</Button>
        ) : null}
      </div>
      <TabPanel idPrefix="atelier" id={tab}>{tab === 'tasks' ? tasksBody() : toolsBody()}</TabPanel>
      {edited === undefined ? null : <AutomationDrawer automation={edited} onClose={() => setEdited(undefined)} />}
    </div>
  )
}
