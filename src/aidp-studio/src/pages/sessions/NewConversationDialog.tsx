import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { routes } from '../../api/actions'
import { f1Keys, useGithubRepos, useLaunchDefaults, useProviders } from '../../api/f1queries'
import { queryKeys, useProjects, useProviderQuotas } from '../../api/queries'
import { apiSend } from '../../api/send'
import type { Project } from '../../api/types'
import { DictationButton } from '../../components/DictationButton'
import { BrowseButton } from '../../components/BrowseButton'
import { showToast } from '../../lib/toast'
import { appendText } from '../../components/useDictation'
import { Pill } from '../../components/ui/Pill'
import { minRemaining, percentLabel } from '../../lib/quotas'
import { Modal } from '../../components/run/Modal'
import { BUTTON, BUTTON_PRIMARY, INPUT, SELECT } from '../../components/ui/classes'
import { MODE_LABELS, type PermissionMode } from './chatCapabilities'
import { groupByProvider } from '../issue/stream'
import { openSessionInWorkspace } from './sessionMeta'

/** A started session, or a queue entry (`status: "queued"`) when the project is busy. */
interface Launched {
  id: string
  status: string
}

const STORAGE_KEY = 'aidp.quickLaunch'

/** What the last launch chose, so the next one starts there. */
interface Remembered {
  projectId?: string
  providerId?: string
  tier?: string
  mode?: PermissionMode
  worktree?: boolean
}

function recall(): Remembered {
  try {
    return JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? '{}') as Remembered
  } catch {
    return {}
  }
}

/** Quick starts: they fill the task, the user completes it. */
const QUICK_TASKS = [
  { label: 'Issue', text: "Implémente l'issue #" },
  { label: 'Fix CI PR', text: 'Corrige la CI de la PR #' },
  { label: 'Review PR', text: 'Fais la review de la PR #' },
]

const pad = (n: number) => String(n).padStart(2, '0')

/** `session/yyyyMMdd-HHmm`, the default branch of a session worktree. */
export function defaultBranch(now = new Date()): string {
  return `session/${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}`
}

const PROVIDER_NAMES: Record<string, string> = { claude: 'Claude', antigravity: 'Antigravity', hermes: 'Hermes' }

/** `Claude (CLI claude)`: the provider name and the CLI behind it. */
function providerLabel(id: string): string {
  const name = PROVIDER_NAMES[id]
  return name ? `${name} (CLI ${id})` : id
}

/** A model id carrying a `provider/model` prefix (Hermes) stays visible next to its label. */
function modelLabel(choice: { id: string; label: string }): string {
  if (choice.label && choice.label !== choice.id && choice.id.includes('/') && !choice.label.includes(choice.id)) return `${choice.label} (${choice.id})`
  return choice.label || choice.id
}

/** « Nouvelle conversation »: any LLM provider, a first message, then the chat page. */
export default function NewConversationDialog({ onClose }: { onClose: () => void }) {
  const [last] = useState(recall)
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const projects = useProjects()
  const providers = useProviders()
  const repos = useGithubRepos()
  const [projectId, setProjectId] = useState(last.projectId ?? '')
  // undefined until the user (or a remembered launch) picks: then hermes, when configured, is the start.
  const [providerId, setProviderId] = useState<string | undefined>(last.providerId)
  const [model, setModel] = useState('')
  const [effort, setEffort] = useState('')
  const [tier, setTier] = useState(last.tier ?? '')
  const [mode, setMode] = useState<PermissionMode | undefined>(last.mode)
  const [prompt, setPrompt] = useState('')
  const [queued, setQueued] = useState(false)
  const [worktree, setWorktree] = useState(last.worktree ?? true)
  const [branch, setBranch] = useState(defaultBranch)
  const [cloning, setCloning] = useState(false)
  // A worktree already created by a failed launch is reused on retry (the branch exists by then).
  const createdWorktree = useRef<{ branch: string; path: string } | null>(null)
  // A repo already cloned by a failed launch is not cloned again on retry.
  const clonedRepo = useRef<{ repo: string; project: Project } | null>(null)

  const found = (providers.data?.providers ?? []).filter((provider) => provider.found)
  const usable = found.filter((candidate) => candidate.sessionPickable)
  const hermes = usable.find((candidate) => candidate.id === 'hermes')
  const wantedProvider = providerId ?? hermes?.id ?? ''
  // Only an explicit, usable choice pins the launch; "Par défaut" leaves the routing to the daemon.
  const pickedProvider = usable.some((candidate) => candidate.id === wantedProvider) ? wantedProvider : ''
  const defaults = useLaunchDefaults(pickedProvider || undefined).data
  const provider = found.find((candidate) => candidate.id === (defaults?.provider ?? pickedProvider))
  // A remembered project that no longer exists is dropped.
  const knownProjects = [...(projects.data ?? []).map((project) => project.id), ...(repos.data ?? []).filter((repo) => !repo.projectId).map((repo) => `g:${repo.nameWithOwner}`)]
  const projectValue = knownProjects.includes(projectId) ? projectId : ''
  const offered = (defaults?.permissionModes ?? []) as PermissionMode[]
  const wantedMode = mode ?? defaults?.permissionMode
  const effectiveMode = (wantedMode && offered.includes(wantedMode as PermissionMode) ? wantedMode : (defaults?.permissionMode ?? 'default')) as PermissionMode
  const tiers = defaults?.tiers ?? []
  const quota = useProviderQuotas().data?.find((candidate) => candidate.provider === provider?.id)
  const lowest = minRemaining(quota)
  const catalog = defaults?.models ?? []
  const chosen = catalog.find((choice) => choice.id === model)
  const chosenEffort = chosen?.efforts.includes(effort) ? effort : (chosen?.defaultEffort ?? '')

  const start = useMutation({
    retry: false,
    mutationFn: async () => {
      let created: { path: string; branch: string } | null = null
      let id = projectValue
      let projectPath = (projects.data ?? []).find((project) => project.id === projectValue)?.path
      if (projectValue.startsWith('g:')) {
        const repo = projectValue.slice(2)
        if (clonedRepo.current?.repo !== repo) {
          setCloning(true)
          try {
            clonedRepo.current = { repo, project: await apiSend<Project>('POST', '/projects/clone', { repo }) }
          } finally {
            setCloning(false)
          }
        }
        id = clonedRepo.current.project.id
        projectPath = clonedRepo.current.project.path
      }
      if (worktree) {
        const reuse = createdWorktree.current
        created =
          reuse && reuse.branch === branch.trim()
            ? reuse
            : await apiSend<{ path: string; branch: string }>('POST', routes.worktreeCreate, {
                path: projectPath,
                branch: branch.trim(),
              })
        createdWorktree.current = created
      }
      return apiSend<Launched>('POST', '/sessions', {
        projectId: id,
        prompt: prompt.trim(),
        origin: { kind: 'studio-chat' },
        autoClose: false,
        permissionMode: effectiveMode,
        ...(pickedProvider ? { provider: pickedProvider } : {}),
        ...(tier && tiers.includes(tier) ? { model: tier } : chosen ? { model: chosen.id } : {}),
        ...(!tier && chosen && chosenEffort ? { effort: chosenEffort } : {}),
        ...(created ? { workspace: { kind: 'path', path: created.path } } : {}),
      })
    },
    onSuccess: (launched) => {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify({ projectId: projectValue, providerId: pickedProvider, tier, mode: effectiveMode, worktree }))
      void queryClient.invalidateQueries({ queryKey: queryKeys.sessions })
      void queryClient.invalidateQueries({ queryKey: queryKeys.projects })
      void queryClient.invalidateQueries({ queryKey: f1Keys.githubRepos })
      if (launched.status === 'queued') setQueued(true)
      else {
        openSessionInWorkspace(launched.id)
        onClose()
        void navigate({ to: '/sessions/$id', params: { id: launched.id } })
      }
    },
  })

  if (queued)
    return (
      <Modal title="Nouvelle session" onClose={onClose}>
        <p className="text-sm text-ink">Projet occupé : la conversation est en file d'attente.</p>
        <button type="button" className={`${BUTTON} mt-3 min-h-11`} onClick={onClose}>
          Fermer
        </button>
      </Modal>
    )
  return (
    <Modal title="Nouvelle session" onClose={onClose}>
      <form
        className="space-y-3"
        onSubmit={(event) => {
          event.preventDefault()
          start.mutate()
        }}
      >
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Projet</span>
          <select className={`${SELECT} min-h-11 w-full`} value={projectValue} onChange={(event) => setProjectId(event.target.value)}>
            <option value="">—</option>
            <optgroup label="Projets">
              {(projects.data ?? []).map((project) => (
                <option key={project.id} value={project.id}>
                  {project.name}
                </option>
              ))}
            </optgroup>
            <optgroup label="GitHub (sera cloné)">
              {(repos.data ?? [])
                .filter((repo) => !repo.projectId)
                .map((repo) => (
                  <option key={repo.nameWithOwner} value={`g:${repo.nameWithOwner}`}>
                    {repo.nameWithOwner}
                    {repo.isPrivate ? ' (privé)' : ''}
                  </option>
                ))}
            </optgroup>
          </select>
          {repos.isError ? <span className="text-err">GitHub indisponible : {repos.error.message}</span> : null}
          <BrowseButton
            className="mt-1 min-h-11"
            onPick={(path) =>
              void apiSend<Project>('POST', '/projects', { path })
                .then(async (project) => {
                  await queryClient.invalidateQueries({ queryKey: queryKeys.projects })
                  if (project?.id) setProjectId(project.id)
                })
                .catch((error: unknown) => showToast(error instanceof Error ? error.message : 'Dossier refusé'))
            }
          />
        </label>
        <label className="block space-y-1 text-xs text-ink-muted">
          <span className="flex items-center gap-2">
            Fournisseur
            {quota?.error ? <Pill tone="muted">{quota.error}</Pill> : lowest !== null ? <Pill tone={lowest < 0.15 ? 'danger' : lowest < 0.4 ? 'warn' : 'ok'}>quota {percentLabel(lowest)}</Pill> : null}
          </span>
          <select
            className={`${SELECT} min-h-11 w-full`}
            value={pickedProvider}
            onChange={(event) => {
              setProviderId(event.target.value)
              setModel('')
              setTier('')
              setEffort('')
            }}
          >
            <option value="">Par défaut{providers.data?.default ? ` (${providers.data.default})` : ''}</option>
            {usable.map((candidate) => {
              const reason = candidate.unavailableReason ?? (candidate.cooldownUntil ? `pause jusqu'à ${candidate.cooldownUntil}` : null)
              return (
                <option key={candidate.id} value={candidate.id} disabled={reason !== null}>
                  {providerLabel(candidate.id)}
                  {reason ? ` — ${reason}` : ''}
                </option>
              )
            })}
          </select>
        </label>
        {tiers.length > 0 ? (
          <label className="block space-y-1 text-xs text-ink-muted">
            <span>Niveau</span>
            <select className={`${SELECT} min-h-11 w-full`} value={tier} onChange={(event) => setTier(event.target.value)}>
              <option value="">Par défaut</option>
              {tiers.map((value) => (
                <option key={value} value={value}>
                  {value}
                </option>
              ))}
            </select>
          </label>
        ) : null}
        {catalog.length > 0 && !tier ? (
          <label className="block space-y-1 text-xs text-ink-muted">
            <span>Modèle</span>
            <select
              className={`${SELECT} min-h-11 w-full`}
              value={chosen?.id ?? ''}
              onChange={(event) => {
                setModel(event.target.value)
                setEffort(catalog.find((choice) => choice.id === event.target.value)?.defaultEffort ?? '')
              }}
            >
              <option value="">Par défaut</option>
              {(groupByProvider(catalog) ?? [{ provider: '', choices: catalog }]).map((group) => {
                const options = group.choices.map((choice) => (
                  <option key={choice.id} value={choice.id}>
                    {modelLabel(choice)}
                  </option>
                ))
                return group.provider ? (
                  <optgroup key={group.provider} label={group.provider}>
                    {options}
                  </optgroup>
                ) : (
                  options
                )
              })}
            </select>
          </label>
        ) : null}
        {!tier && chosen && chosen.efforts.length > 0 ? (
          <label className="block space-y-1 text-xs text-ink-muted">
            <span>Effort</span>
            <select className={`${SELECT} min-h-11 w-full`} value={chosenEffort} onChange={(event) => setEffort(event.target.value)}>
              {chosen.efforts.map((level) => (
                <option key={level} value={level}>
                  {level}
                </option>
              ))}
            </select>
          </label>
        ) : null}
        <div className="space-y-1 text-xs text-ink-muted">
          <span>Mode</span>
          <div role="group" aria-label="Mode Plan ou Build" className="inline-flex w-full rounded-sm border border-line bg-canvas p-0.5">
            <button
              type="button"
              aria-pressed={effectiveMode !== 'plan'}
              className={`min-h-10 pointer-coarse:min-h-11 flex-1 rounded-xs px-3 text-xs font-medium transition-colors ${effectiveMode !== 'plan' ? 'bg-accent text-on-accent' : 'text-ink-muted hover:text-ink'}`}
              onClick={() => {
                if (effectiveMode === 'plan') {
                  const fallback = offered.includes('default') ? 'default' : (offered.find((m) => m !== 'plan') ?? 'default')
                  setMode(fallback)
                }
              }}
            >
              Build
            </button>
            <button
              type="button"
              aria-pressed={effectiveMode === 'plan'}
              disabled={!offered.includes('plan')}
              title={offered.includes('plan') ? 'Planifier sans modifier les fichiers (--permission-mode plan)' : 'Mode Plan non disponible pour ce fournisseur'}
              className={`min-h-10 pointer-coarse:min-h-11 flex-1 rounded-xs px-3 text-xs font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-45 ${effectiveMode === 'plan' ? 'bg-accent text-on-accent' : 'text-ink-muted hover:text-ink'}`}
              onClick={() => setMode('plan')}
            >
              Plan
            </button>
          </div>
        </div>
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Permissions</span>
          <select className={`${SELECT} min-h-11 w-full`} value={effectiveMode} onChange={(event) => setMode(event.target.value as PermissionMode)}>
            {offered.map((value) => (
              <option key={value} value={value}>
                {MODE_LABELS[value]}
              </option>
            ))}
          </select>
          {defaults?.permissionNote ? <span className="text-accent">Note : {defaults.permissionNote}.</span> : null}
        </label>
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Tâche</span>
          <span className="flex flex-wrap gap-2">
            {QUICK_TASKS.map((task) => (
              <button key={task.label} type="button" className={`${BUTTON} min-h-11`} onClick={() => setPrompt(task.text)}>
                {task.label}
              </button>
            ))}
          </span>
          <span className="flex flex-wrap items-start gap-2">
            <textarea
              className={`${INPUT} min-h-32 min-w-0 flex-1`}
              rows={6}
              value={prompt}
              onChange={(event) => setPrompt(event.target.value)}
              onFocus={(event) => {
                const field = event.currentTarget
                window.setTimeout(() => field.scrollIntoView({ block: 'center', behavior: 'smooth' }), 300)
              }}
            />
            <DictationButton onAppend={(t) => setPrompt((v) => appendText(v, t))} />
          </span>
        </label>
        <label className="flex min-h-11 items-center gap-2 text-sm text-ink">
          <input type="checkbox" className="size-5" checked={worktree} onChange={(event) => setWorktree(event.target.checked)} />
          Nouveau worktree
        </label>
        {worktree ? (
          <label className="block space-y-1 text-xs text-ink-muted">
            <span>Branche du worktree</span>
            <input className={`${INPUT} min-h-11 w-full`} value={branch} onChange={(event) => setBranch(event.target.value)} />
          </label>
        ) : null}
        {start.error ? (
          <p className="rounded-sm border border-err/50 bg-err/10 p-2 text-xs text-err" role="alert">
            {start.error.message}
          </p>
        ) : null}
        <div className="sticky bottom-0 z-10 -mx-4 -mb-4 flex justify-end gap-2 rounded-b-card border-t border-line bg-card p-3">
          <button type="button" className={`${BUTTON} min-h-11`} onClick={onClose}>
            Annuler
          </button>
          <button type="submit" className={`${BUTTON_PRIMARY} min-h-11`} disabled={start.isPending || !projectValue || !prompt.trim() || (worktree && !branch.trim())}>
            {cloning ? 'Clonage…' : start.isPending ? 'Démarrage…' : 'Démarrer'}
          </button>
        </div>
      </form>
    </Modal>
  )
}
