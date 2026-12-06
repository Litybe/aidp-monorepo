import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { routes } from '../../api/actions'
import { f1Keys, firstEffort, useGithubRepos, useProviderModels, useProviders } from '../../api/f1queries'
import { queryKeys, useProjects, useProviderQuotas } from '../../api/queries'
import { apiSend } from '../../api/send'
import type { Project } from '../../api/types'
import { DictationButton } from '../../components/DictationButton'
import { appendText } from '../../components/useDictation'
import { Pill } from '../../components/ui/Pill'
import { minRemaining, percentLabel } from '../../lib/quotas'
import { Modal } from '../../components/run/Modal'
import { BUTTON, BUTTON_PRIMARY, INPUT, SELECT } from '../../components/ui/classes'
import { useGeneral } from '../settings/queries'
import { capabilitiesOf, MODE_LABELS, PERMISSION_MODE_LIST, type PermissionMode } from './chatCapabilities'
import { openSessionInWorkspace } from './sessionMeta'

/** A started session, or a queue entry (`status: "queued"`) when the project is busy. */
interface Launched {
  id: string
  status: string
}

/** The daemon stores `bypassPermissions` where the chat says `bypass`; anything unknown is the usual default. */
function storedMode(stored: string | null | undefined): PermissionMode {
  const mode = stored === 'bypassPermissions' ? 'bypass' : stored
  return PERMISSION_MODE_LIST.find((known) => known === mode) ?? 'default'
}

const pad = (n: number) => String(n).padStart(2, '0')

/** `session/yyyyMMdd-HHmm`, the default branch of a session worktree. */
export function defaultBranch(now = new Date()): string {
  return `session/${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}`
}

/** « Nouvelle conversation »: any LLM provider, a first message, then the chat page. */
export default function NewConversationDialog({ onClose }: { onClose: () => void }) {
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const projects = useProjects()
  const providers = useProviders()
  const repos = useGithubRepos()
  const [projectId, setProjectId] = useState('')
  const [providerId, setProviderId] = useState('')
  const [model, setModel] = useState('')
  const [effort, setEffort] = useState('')
  const general = useGeneral()
  const [picked, setMode] = useState<PermissionMode | null>(null)
  const mode = picked ?? storedMode(general.data?.effective.sessions?.default_permission_mode)
  const [prompt, setPrompt] = useState('')
  const [queued, setQueued] = useState(false)
  const [worktree, setWorktree] = useState(false)
  const [branch, setBranch] = useState(defaultBranch)
  const [cloning, setCloning] = useState(false)
  // A worktree already created by a failed launch is reused on retry (the branch exists by then).
  const createdWorktree = useRef<{ branch: string; path: string } | null>(null)
  // A repo already cloned by a failed launch is not cloned again on retry.
  const clonedRepo = useRef<{ repo: string; project: Project } | null>(null)

  const usable = (providers.data?.providers ?? []).filter((provider) => provider.found)
  const provider = usable.find((candidate) => candidate.id === (providerId || providers.data?.default))
  const caps = capabilitiesOf(provider?.runner)
  const effectiveMode = caps.modes.includes(mode) ? mode : (caps.modes[0] ?? 'default')
  const quota = useProviderQuotas().data?.find((candidate) => candidate.provider === (provider?.id ?? providerId))
  const lowest = minRemaining(quota)
  const catalog = useProviderModels(provider?.id).data?.models ?? []
  const chosen = catalog.find((choice) => choice.id === model)
  const chosenEffort = chosen?.efforts.includes(effort) ? effort : firstEffort(chosen)

  const start = useMutation({
    retry: false,
    mutationFn: async () => {
      let created: { path: string; branch: string } | null = null
      let id = projectId
      let projectPath = (projects.data ?? []).find((project) => project.id === projectId)?.path
      if (projectId.startsWith('g:')) {
        const repo = projectId.slice(2)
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
        ...(providerId ? { provider: providerId } : {}),
        ...(chosen ? { model: chosen.id } : {}),
        ...(chosen && chosenEffort ? { effort: chosenEffort } : {}),
        ...(created ? { workspace: { kind: 'path', path: created.path } } : {}),
      })
    },
    onSuccess: (launched) => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.sessions })
      void queryClient.invalidateQueries({ queryKey: queryKeys.projects })
      void queryClient.invalidateQueries({ queryKey: f1Keys.githubRepos })
      if (launched.status === 'queued') setQueued(true)
      else {
        openSessionInWorkspace(launched.id)
        void navigate({ to: '/sessions/$id', params: { id: launched.id } })
      }
    },
  })

  if (queued)
    return (
      <Modal title="Nouvelle conversation" onClose={onClose}>
        <p className="text-sm text-ink">Projet occupé : la conversation est en file d'attente.</p>
        <button type="button" className={`${BUTTON} mt-3 min-h-11`} onClick={onClose}>
          Fermer
        </button>
      </Modal>
    )
  return (
    <Modal title="Nouvelle conversation" onClose={onClose}>
      <form
        className="space-y-3"
        onSubmit={(event) => {
          event.preventDefault()
          start.mutate()
        }}
      >
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Projet</span>
          <select className={`${SELECT} min-h-11 w-full`} value={projectId} onChange={(event) => setProjectId(event.target.value)}>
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
          {repos.isError ? <span className="text-rose-300">GitHub indisponible : {repos.error.message}</span> : null}
        </label>
        <label className="block space-y-1 text-xs text-ink-muted">
          <span className="flex items-center gap-2">
            Fournisseur
            {quota?.error ? <Pill tone="muted">{quota.error}</Pill> : lowest !== null ? <Pill tone={lowest < 0.15 ? 'danger' : lowest < 0.4 ? 'warn' : 'ok'}>quota {percentLabel(lowest)}</Pill> : null}
          </span>
          <select
            className={`${SELECT} min-h-11 w-full`}
            value={providerId}
            onChange={(event) => {
              setProviderId(event.target.value)
              setModel('')
              setEffort('')
            }}
          >
            <option value="">Par défaut{providers.data?.default ? ` (${providers.data.default})` : ''}</option>
            {usable.map((candidate) => {
              const reason = candidate.unavailableReason ?? (candidate.cooldownUntil ? `pause jusqu'à ${candidate.cooldownUntil}` : null)
              return (
                <option key={candidate.id} value={candidate.id} disabled={reason !== null}>
                  {candidate.id}
                  {reason ? ` — ${reason}` : ''}
                </option>
              )
            })}
          </select>
        </label>
        {catalog.length > 0 ? (
          <label className="block space-y-1 text-xs text-ink-muted">
            <span>Modèle</span>
            <select
              className={`${SELECT} min-h-11 w-full`}
              value={chosen?.id ?? ''}
              onChange={(event) => {
                setModel(event.target.value)
                setEffort(firstEffort(catalog.find((choice) => choice.id === event.target.value)))
              }}
            >
              <option value="">Par défaut</option>
              {catalog.map((choice) => (
                <option key={choice.id} value={choice.id}>
                  {choice.label || choice.id}
                </option>
              ))}
            </select>
          </label>
        ) : null}
        {chosen && chosen.efforts.length > 0 ? (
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
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Permissions</span>
          <select className={`${SELECT} min-h-11 w-full`} value={effectiveMode} onChange={(event) => setMode(event.target.value as PermissionMode)}>
            {caps.modes.map((value) => (
              <option key={value} value={value}>
                {MODE_LABELS[value]}
              </option>
            ))}
          </select>
          {caps.note ? <span className="text-amber-300">Note : {caps.note}.</span> : null}
        </label>
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Premier message</span>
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
          <p className="rounded-md border border-rose-900/60 bg-rose-950/30 p-2 text-xs text-rose-300" role="alert">
            {start.error.message}
          </p>
        ) : null}
        <div className="sticky bottom-0 z-10 -mx-4 -mb-4 flex justify-end gap-2 rounded-b-card border-t border-line bg-card p-3">
          <button type="button" className={`${BUTTON} min-h-11`} onClick={onClose}>
            Annuler
          </button>
          <button type="submit" className={`${BUTTON_PRIMARY} min-h-11`} disabled={start.isPending || !projectId || !prompt.trim() || (worktree && !branch.trim())}>
            {cloning ? 'Clonage…' : start.isPending ? 'Démarrage…' : 'Démarrer'}
          </button>
        </div>
      </form>
    </Modal>
  )
}
