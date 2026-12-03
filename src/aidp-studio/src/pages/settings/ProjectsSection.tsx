import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState, type FormEvent } from 'react'
import { queryKeys, useGatewayStatus, useProjects } from '../../api/queries'
import { apiSend, fieldErrors } from '../../api/send'
import type { GatewayStatus, Project } from '../../api/types'
import type { GeneralSettings } from '../../api/types/general'
import { Async } from '../../components/Async'
import { BUTTON_DANGER, INPUT } from '../../components/ui/classes'
import { formatDateTime } from '../../lib/format'
import { useGeneralDraft, type GeneralKey } from './generalDraft'
import { BTN, ChipInput, Errors, FIELD } from './providersParts'
import { useGeneral, useSaveGeneral } from './queries'
import { Field, Group, ReadOnlyRow, SectionFooter, SectionShell, useReportDirty } from './settingsParts'

const KEYS: readonly GeneralKey[] = ['vault', 'clone_root', 'daemon.allowed_roots']

const selectDaemon = (status: GatewayStatus) => ({
  vault: status.vault,
  stateDir: status.stateDir,
  skillRoot: status.skillRoot,
  startedAt: status.startedAt,
})

function PathsForm({ settings }: { settings: GeneralSettings }) {
  const save = useSaveGeneral()
  const form = useGeneralDraft(settings, KEYS)
  useReportDirty(form.dirty)
  const field = (key: GeneralKey) => ({
    keyName: key,
    env: settings.env[key],
    restart: settings.restart.includes(key),
    errors: fieldErrors(save.error, key),
  })
  const text = (key: GeneralKey) => (
    <input
      id={key}
      className={FIELD}
      disabled={settings.env[key] !== undefined}
      value={String(form.shown(key) ?? '')}
      onChange={(event) => form.set(key, event.target.value.trim() === '' ? null : event.target.value)}
    />
  )
  const roots = (form.shown('daemon.allowed_roots') as string[] | null) ?? []
  function submit(event: FormEvent) {
    event.preventDefault()
    if (form.patch) save.mutate(form.patch)
  }
  return (
    <form onSubmit={submit} className="flex flex-col gap-4" aria-label="Chemins du daemon">
      <Group title="Dossiers de travail">
        <Field label="Vault (dossier des artefacts des runs)" help="Dossier Obsidian où AIDP écrit les notes et artefacts de chaque run." htmlFor="vault" {...field('vault')}>
          {text('vault')}
        </Field>
        <Field label="Dossier des clones" help="Où sont clonés les dépôts GitHub ajoutés depuis l’application." htmlFor="clone_root" {...field('clone_root')}>
          {text('clone_root')}
        </Field>
        <Field label="Dossiers autorisés" help="Racines que le daemon peut lire et modifier. Vide : les projets et le vault uniquement." {...field('daemon.allowed_roots')}>
          <ChipInput label="Dossiers autorisés" value={roots} disabled={settings.env['daemon.allowed_roots'] !== undefined} placeholder="D:/projets" onChange={(list) => form.set('daemon.allowed_roots', list.length > 0 ? list : null)} />
        </Field>
      </Group>
      <SectionFooter dirty={form.dirty} pending={save.isPending} error={save.error} saved={save.data} reload={save.data?.reloadRequired === true} onCancel={form.cancel} />
    </form>
  )
}

/** One project: its checkout path and its test checkout (`PUT /api/projects/:id`), remove (`DELETE`). */
function ProjectRow({ project }: { project: Project }) {
  const queryClient = useQueryClient()
  const [path, setPath] = useState(project.path)
  const [test, setTest] = useState(project.testCheckout ?? '')
  const refresh = () => queryClient.invalidateQueries({ queryKey: queryKeys.projects })
  const save = useMutation({
    retry: false,
    mutationFn: () => apiSend('PUT', `/projects/${encodeURIComponent(project.id)}`, { path: path.trim(), testCheckout: test.trim() === '' ? null : test.trim() }),
    onSuccess: refresh,
  })
  const remove = useMutation({
    retry: false,
    mutationFn: () => apiSend('DELETE', `/projects/${encodeURIComponent(project.id)}`),
    onSuccess: refresh,
  })
  const changed = path.trim() !== project.path || test.trim() !== (project.testCheckout ?? '')
  const error = save.error ?? remove.error
  return (
    <li className="flex min-w-0 flex-col gap-2 rounded-card border border-line p-3">
      <div className="flex items-center gap-2">
        <h4 className="min-w-0 flex-1 truncate text-sm font-semibold text-ink">{project.name}</h4>
        <button
          type="button"
          className={`${BUTTON_DANGER} min-h-11 md:min-h-0`}
          aria-label={`Retirer ${project.name}`}
          disabled={remove.isPending}
          onClick={() => {
            if (window.confirm(`Retirer le projet ${project.name} d’AIDP ? Les fichiers du dossier ne sont pas supprimés.`)) remove.mutate()
          }}
        >
          Retirer
        </button>
      </div>
      <label className="flex flex-col gap-1 text-xs text-ink-muted" htmlFor={`path-${project.id}`}>
        Dossier du projet
        <input id={`path-${project.id}`} className={FIELD} value={path} onChange={(event) => setPath(event.target.value)} />
      </label>
      <label className="flex flex-col gap-1 text-xs text-ink-muted" htmlFor={`test-${project.id}`}>
        Dossier de test (optionnel : copie du projet utilisée par les tests, vide = aucune)
        <input id={`test-${project.id}`} className={FIELD} value={test} onChange={(event) => setTest(event.target.value)} />
      </label>
      <div className="flex flex-wrap items-center gap-2">
        <button type="button" className={`${BTN} min-h-11 md:min-h-0`} aria-label={`Enregistrer ${project.name}`} disabled={save.isPending || !changed || path.trim() === ''} onClick={() => save.mutate()}>
          {save.isPending ? 'Enregistrement…' : 'Enregistrer'}
        </button>
        {save.isSuccess && !changed ? <span className="text-xs text-emerald-400">Enregistré.</span> : null}
        <Errors messages={error instanceof Error ? [error.message] : []} />
      </div>
    </li>
  )
}

function ProjectList() {
  const queryClient = useQueryClient()
  const projects = useProjects()
  const [path, setPath] = useState('')
  const refresh = () => queryClient.invalidateQueries({ queryKey: queryKeys.projects })
  const add = useMutation({
    retry: false,
    mutationFn: () => apiSend('POST', '/projects', { path: path.trim() }),
    onSuccess: () => {
      setPath('')
      return refresh()
    },
  })
  const discover = useMutation({ retry: false, mutationFn: () => apiSend('POST', '/projects/discover', {}), onSuccess: refresh })
  return (
    <Group title="Projets" hint="Les dépôts que AIDP connaît. Retirer un projet ne supprime aucun fichier.">
      <Async query={projects} what="Projets">
        {(list) => (
          <ul className="flex flex-col gap-3">
            {list.length === 0 ? <p className="text-xs text-ink-faint">Aucun projet.</p> : null}
            {list.map((project) => (
              <ProjectRow key={project.id} project={project} />
            ))}
          </ul>
        )}
      </Async>
      <form
        className="flex flex-col gap-2 md:flex-row md:items-end"
        aria-label="Ajouter un projet"
        onSubmit={(event) => {
          event.preventDefault()
          if (path.trim() !== '') add.mutate()
        }}
      >
        <label className="flex min-w-0 flex-1 flex-col gap-1 text-xs text-ink-muted">
          Dossier du nouveau projet
          <input className={`${INPUT} min-h-11 md:min-h-0`} value={path} placeholder="D:/projets/mon-jeu" onChange={(event) => setPath(event.target.value)} />
        </label>
        <button type="submit" className={`${BTN} min-h-11 md:min-h-0`} disabled={add.isPending || path.trim() === ''}>
          Ajouter un projet
        </button>
      </form>
      <Errors messages={add.error instanceof Error ? [add.error.message] : []} />
      <div className="flex flex-wrap items-center gap-2">
        <button type="button" className={`${BTN} min-h-11 md:min-h-0`} disabled={discover.isPending} onClick={() => discover.mutate()}>
          {discover.isPending ? 'Recherche…' : 'Découvrir les dépôts voisins'}
        </button>
        {discover.isSuccess ? <span className="text-xs text-emerald-400">Recherche terminée.</span> : null}
        <Errors messages={discover.error instanceof Error ? [discover.error.message] : []} />
      </div>
    </Group>
  )
}

/** « Projets »: where the daemon keeps its files and which repositories it works on. */
export function ProjectsSection() {
  const daemon = useGatewayStatus(selectDaemon).data
  const general = useGeneral()
  return (
    <SectionShell title="Projets" description="Les dossiers que le daemon utilise et les projets sur lesquels il travaille.">
      {daemon ? (
        <Group title="Daemon (lecture seule)">
          <dl className="grid grid-cols-[8rem_1fr] gap-y-1 text-xs">
            <ReadOnlyRow label="Vault actif">{daemon.vault ?? 'désactivé'}</ReadOnlyRow>
            <ReadOnlyRow label="État du daemon">{daemon.stateDir}</ReadOnlyRow>
            <ReadOnlyRow label="Skill">{daemon.skillRoot ?? '—'}</ReadOnlyRow>
            <ReadOnlyRow label="Démarré">{formatDateTime(daemon.startedAt)}</ReadOnlyRow>
          </dl>
        </Group>
      ) : null}
      <Async query={general} what="Chemins du daemon">
        {(settings) => <PathsForm settings={settings} />}
      </Async>
      <ProjectList />
    </SectionShell>
  )
}
