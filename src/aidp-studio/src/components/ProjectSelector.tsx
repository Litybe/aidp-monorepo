import { Select } from './ui/Fields'
import { createContext, useContext, useSyncExternalStore } from 'react'
import { useProjects } from '../api/queries'
import { Icon } from './ui/Icon'

const STORAGE_KEY = 'aidp-studio.project'

function readStored(): string | null {
  try {
    return localStorage.getItem(STORAGE_KEY)
  } catch {
    return null
  }
}

const listeners = new Set<() => void>()
let memory: string | null = null

const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

function writeStored(projectId: string): void {
  memory = projectId
  try {
    localStorage.setItem(STORAGE_KEY, projectId)
  } catch {
    // Private mode or storage disabled: the choice lasts for this page only.
  }
  for (const listener of listeners) listener()
}

const readSelected = () => memory ?? readStored()

/** Id of the project picked in the selector (the first one by default); null while none is registered. */
export function useCurrentProject(): string | null {
  const selected = useSyncExternalStore(subscribe, readSelected, () => null)
  const list = useProjects().data ?? []
  return (list.find((project) => project.id === selected) ?? list[0])?.id ?? null
}

/** A project other than the selected one for the queries below it: a Unity card of a chat follows its session's project. */
export const ProjectOverrideContext = createContext<string | null>(null)

/** Makes `projectId` the selected project, as the selector does. */
export const selectProject = (projectId: string): void => writeStored(projectId)

/** The project of the code below: a Unity card of a chat gives its session's, elsewhere the selected one. */
export function useScopedProject(): string | null {
  const override = useContext(ProjectOverrideContext)
  const current = useCurrentProject()
  return override ?? current
}

/** Query parameter `?project=<id>` when multiple projects are registered; `ready` avoids firing before `/projects` resolves. */
export function useActiveProjectParam(): { project: string | null; ready: boolean } {
  const projects = useProjects()
  const current = useCurrentProject()
  const override = useContext(ProjectOverrideContext)
  const list = projects.data ?? []
  return {
    project: list.length > 1 ? (override ?? current) : null,
    ready: !projects.isPending,
  }
}

/** The registered repositories (`GET /api/projects`); a plain label when there is none. */
export function ProjectSelector({ className = '' }: { className?: string }) {
  const projects = useProjects()
  const selected = useSyncExternalStore(subscribe, readSelected, () => null)
  const list = projects.data ?? []
  if (list.length === 0) {
    return (
      <span className={`flex items-center gap-1.5 text-ink-faint ${className}`}>
        <Icon name="github" size={14} />
        {projects.isPending ? '…' : 'aucun projet'}
      </span>
    )
  }
  const current = list.find((project) => project.id === selected) ?? list[0]
  return (
    <label className={`relative flex items-center ${className}`}>
      <Icon name="github" size={14} className="pointer-events-none absolute left-2 text-ink-faint" />
      <Select
        aria-label="Projet"
        className="h-[30px] w-full cursor-pointer rounded-sm border border-line bg-card pl-7 pr-7 text-[13px] font-semibold text-ink hover:border-line-strong"
        value={current?.id ?? ''}
        onChange={(event) => writeStored(event.target.value)}
      >
        {list.map((project) => (
          <option key={project.id} value={project.id}>
            {project.name}
          </option>
        ))}
      </Select>
    </label>
  )
}
