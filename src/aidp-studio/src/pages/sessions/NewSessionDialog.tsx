import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { f1Keys, type RemoteSession, useGithubRepos } from '../../api/f1queries'
import { queryKeys, useProjects } from '../../api/queries'
import { apiSend } from '../../api/send'
import type { Project } from '../../api/types'
import { Modal } from '../../components/run/Modal'
import { BUTTON, BUTTON_PRIMARY, INPUT } from '../../components/ui/classes'

interface Choice {
  key: string
  label: string
  note: string
  projectId?: string
  repo?: string
}

/** « Nouvelle session »: a Remote Control session on a registered project or on a GitHub repo (cloned first). */
export default function NewSessionDialog({ onClose }: { onClose: () => void }) {
  const queryClient = useQueryClient()
  const projects = useProjects()
  const repos = useGithubRepos()
  const [filter, setFilter] = useState('')
  const [name, setName] = useState('')
  const [chosen, setChosen] = useState<string | null>(null)
  const [cloning, setCloning] = useState(false)

  const discover = useMutation({
    retry: false,
    mutationFn: () => apiSend('POST', '/projects/discover', {}),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: queryKeys.projects }),
  })

  const choices: Choice[] = [
    ...(projects.data ?? []).map((project: Project) => ({ key: `p:${project.id}`, label: project.name, note: 'sur le PC', projectId: project.id })),
    ...(repos.data ?? [])
      .filter((repo) => !repo.projectId)
      .map((repo) => ({ key: `g:${repo.nameWithOwner}`, label: repo.nameWithOwner, note: `GitHub — sera cloné${repo.isPrivate ? ' (privé)' : ''}`, repo: repo.nameWithOwner })),
  ]
  const needle = filter.trim().toLowerCase()
  const shown = choices.filter((choice) => choice.label.toLowerCase().includes(needle))
  const selected = choices.find((choice) => choice.key === chosen)

  const start = useMutation({
    retry: false,
    mutationFn: async (choice: Choice) => {
      let projectId = choice.projectId
      if (!projectId && choice.repo) {
        setCloning(true)
        try {
          projectId = (await apiSend<Project>('POST', '/projects/clone', { repo: choice.repo })).id
        } finally {
          setCloning(false)
        }
      }
      const label = name.trim()
      return apiSend<RemoteSession>('POST', '/remote-sessions', label ? { projectId, name: label } : { projectId })
    },
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: f1Keys.remoteSessions })
      void queryClient.invalidateQueries({ queryKey: queryKeys.projects })
      void queryClient.invalidateQueries({ queryKey: f1Keys.githubRepos })
      onClose()
    },
  })

  return (
    <Modal title="Nouvelle session" onClose={onClose}>
      <form
        className="space-y-3"
        onSubmit={(event) => {
          event.preventDefault()
          if (selected) start.mutate(selected)
        }}
      >
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Rechercher un dépôt</span>
          <input className={`${INPUT} min-h-11 w-full`} value={filter} onChange={(event) => setFilter(event.target.value)} />
        </label>
        <button type="button" className={`${BUTTON} min-h-11`} disabled={discover.isPending} onClick={() => discover.mutate()}>
          {discover.isPending ? 'Recherche…' : 'Rechercher les dépôts du PC'}
        </button>
        {discover.error ? <p className="text-xs text-rose-300">{discover.error.message}</p> : null}
        {repos.isError ? <p className="text-xs text-rose-300">GitHub indisponible : {repos.error.message}</p> : null}
        <ul className="max-h-64 space-y-1 overflow-y-auto" aria-label="Dépôts">
          {shown.map((choice) => (
            <li key={choice.key}>
              <button
                type="button"
                aria-pressed={choice.key === chosen}
                className={`${BUTTON} flex min-h-11 w-full items-center justify-between gap-2 text-left ${choice.key === chosen ? 'border-line-strong' : ''}`}
                onClick={() => setChosen(choice.key)}
              >
                <span className="min-w-0 truncate">{choice.label}</span>
                <span className="shrink-0 text-xs text-ink-faint">{choice.note}</span>
              </button>
            </li>
          ))}
          {shown.length === 0 && !projects.isPending ? <li className="text-xs text-ink-faint">Aucun dépôt.</li> : null}
        </ul>
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Nom de la session (facultatif)</span>
          <input className={`${INPUT} min-h-11 w-full`} value={name} onChange={(event) => setName(event.target.value)} />
        </label>
        {start.error ? (
          <p className="rounded-md border border-rose-900/60 bg-rose-950/30 p-2 text-xs text-rose-300" role="alert">
            {start.error.message}
          </p>
        ) : null}
        <div className="flex justify-end gap-2">
          <button type="button" className={`${BUTTON} min-h-11`} onClick={onClose}>
            Annuler
          </button>
          <button type="submit" className={`${BUTTON_PRIMARY} min-h-11`} disabled={start.isPending || !selected}>
            {cloning ? 'Clonage…' : start.isPending ? 'Démarrage…' : 'Démarrer'}
          </button>
        </div>
      </form>
    </Modal>
  )
}
