import { TextInput } from '../../components/ui/Fields'
import { Button } from '../../components/ui/Button'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate, useSearch } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { apiSend } from '../../api/http'
import { routes } from '../../api/actions'
import { f1Keys, useFolderCommands, useGitBranches, useGithubRepos, useLaunchDefaults, useProviders, useRefreshModels } from '../../api/f1queries'
import { queryKeys, useProjects, useProviderQuotas } from '../../api/queries'
import type { Project } from '../../api/types'
import { BrowseButton } from '../../components/BrowseButton'
import { useCurrentProject } from '../../components/ProjectSelector'
import { BUTTON_ICON } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { PillChoices } from '../../components/ui/PillChoices'
import { Popover, PopoverItem } from '../../components/ui/Popover'
import { Switch } from '../../components/ui/Switch'
import { useIsMobile } from '../../lib/media'
import { providerName } from '../../lib/providerLabel'
import { maxUsed, percentLabel } from '../../lib/quotas'
import { showToast } from '../../lib/toast'
import { UserBubble } from './ChatCard'
import { MODE_LABELS, type PermissionMode } from './chatCapabilities'
import { Composer } from './Composer'
import { filePayload, imagePayload, isImageFile, textWithLinks, type ComposerMessage } from './composerFiles'
import { ModelEffortPicker } from './ModelEffortPicker'
import { NEW_SESSION_DRAFT, sessionBranch } from './newSession'
import { openSessionInWorkspace } from './sessionMeta'
import { readStoredJson, writeStored } from '../../lib/storage'

const STORAGE_KEY = 'aidp.quickLaunch'
const FORM_ID = 'new-session'
/** Prefix of a GitHub repository that is not a project yet: it is cloned by the launch. */
const REPO_PREFIX = 'g:'
const LABEL = 'px-2 pt-1.5 pb-1 text-[11px] text-ink-faint'

/** What the last launch chose, so the next one starts there. */
interface Remembered {
  projectId?: string
  providerId?: string
  model?: string
  effort?: string
  mode?: PermissionMode
  worktree?: boolean
}

/** `claude` as a title: `Claude`. */
const providerTitle = (id: string) => providerName(id).replace(/^./, (first) => first.toUpperCase())

const recall = (): Remembered => (readStoredJson(STORAGE_KEY) ?? {}) as Remembered

/** Popover list with a search field. */
function SearchList({ label, groups, value, onPick }: { label: string; groups: { title?: string; items: { id: string; label: string; hint?: string }[] }[]; value: string; onPick: (id: string) => void }) {
  const [query, setQuery] = useState('')
  const wanted = query.trim().toLowerCase()
  return (
    <>
      <TextInput type="search" aria-label={label} placeholder={label} className="w-full text-xs" value={query} onChange={(event) => setQuery(event.target.value)} />
      <div className="mt-1 max-h-[min(18rem,40dvh)] overflow-y-auto">
        {groups.map((group, index) => {
          const items = group.items.filter((item) => item.label.toLowerCase().includes(wanted))
          return items.length === 0 ? null : (
            <div key={group.title ?? index}>
              {group.title ? <div className={LABEL}>{group.title}</div> : null}
              {items.map((item) => (
                <PopoverItem key={item.id} label={item.label} hint={item.hint} selected={item.id === value} onClick={() => onPick(item.id)} />
              ))}
            </div>
          )
        })}
      </div>
    </>
  )
}

/** `/sessions/new`: the chat before its first message. Nothing exists on the daemon until it is sent. */
export default function NewSessionPage() {
  const { project } = useSearch({ strict: false }) as { project?: string }
  return <NewSession key={project ?? ''} initialProjectId={project} />
}

function NewSession({ initialProjectId }: { initialProjectId: string | undefined }) {
  const [last] = useState(recall)
  const mobile = useIsMobile()
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const projects = useProjects().data ?? []
  const providers = useProviders()
  const repos = useGithubRepos()
  const current = useCurrentProject()
  const [projectId, setProjectId] = useState(initialProjectId ?? last.projectId ?? '')
  // undefined until the user (or a remembered launch) picks: then hermes, when configured, is the start.
  const [providerId, setProviderId] = useState(last.providerId)
  const [model, setModel] = useState(last.model ?? '')
  const [effort, setEffort] = useState(last.effort ?? '')
  const [mode, setMode] = useState(last.mode)
  const [worktree, setWorktree] = useState(last.worktree ?? true)
  // Empty: the daemon starts from the default branch of GitHub, fetched at that moment.
  const [base, setBase] = useState('')
  const [branchName, setBranchName] = useState('')
  const [step, setStep] = useState('')
  const [sending, setSending] = useState('')
  // What a failed launch already made is reused on retry.
  const createdWorktree = useRef<{ from: string; base: string; branch: string; path: string } | null>(null)

  const newRepos = (repos.data ?? []).filter((repo) => !repo.projectId)
  const known = projects.some((project) => project.id === projectId) || newRepos.some((repo) => REPO_PREFIX + repo.nameWithOwner === projectId)
  const projectValue = known ? projectId : (current ?? '')
  const chosenProject = projects.find((project) => project.id === projectValue)
  const branchList = useGitBranches(chosenProject?.path)
  const branches = branchList.data
  const commands = useFolderCommands(chosenProject?.path).data
  const canWorktree = branches?.isRepo !== false
  const inWorktree = worktree && canWorktree
  const defaultBase = branches?.defaultBranch ?? branches?.current ?? ''
  const baseShown = base || defaultBase
  const branch = branchName.trim()
  const branchExists = Boolean(branches && [...branches.branches, ...(branches.remoteBranches ?? [])].includes(branch))

  const usable = (providers.data?.providers ?? []).filter((provider) => provider.found && provider.sessionPickable)
  const ready = usable.filter((provider) => !provider.unavailableReason && !provider.cooldownUntil)
  const wantedProvider = providerId ?? ready.find((provider) => provider.id === 'hermes')?.id ?? ''
  // Only an explicit, usable choice pins the launch; « Par défaut » leaves the routing to the daemon.
  const pickedProvider = ready.some((provider) => provider.id === wantedProvider) ? wantedProvider : ''
  const launchDefaults = useLaunchDefaults(pickedProvider || undefined)
  const defaults = launchDefaults.data
  const refreshModels = useRefreshModels(pickedProvider || undefined)
  // The worktree and the permission mode depend on these answers.
  const settling = providers.isLoading || launchDefaults.isLoading || branchList.isLoading
  const quota = useProviderQuotas().data?.find((candidate) => candidate.provider === (defaults?.provider ?? pickedProvider))
  const used = maxUsed(quota)
  const offered = (defaults?.permissionModes ?? []) as PermissionMode[]
  const effectiveMode = mode && offered.includes(mode) ? mode : ((defaults?.permissionMode ?? 'default') as PermissionMode)
  const catalog = defaults?.models ?? []
  const chosen = catalog.find((choice) => choice.id === model)
  const chosenEffort = chosen?.efforts.includes(effort) ? effort : (chosen?.defaultEffort ?? '')

  const start = useMutation({
    retry: false,
    mutationFn: async ({ text, files, links }: ComposerMessage) => {
      let target = chosenProject
      if (!target) {
        setStep('Clonage du dépôt…')
        target = await apiSend<Project>('POST', '/projects/clone', { repo: projectValue.slice(REPO_PREFIX.length) })
        // A retry then starts from the cloned project.
        await queryClient.invalidateQueries({ queryKey: queryKeys.projects })
        setProjectId(target.id)
      }
      const made = createdWorktree.current
      if (inWorktree && (made?.from !== target.id || made.base !== baseShown || made.branch !== branch)) {
        setStep(branchExists ? `Création du worktree sur ${branch}…` : `Création du worktree${baseShown ? ` depuis ${baseShown}` : ''}…`)
        const { path } = await apiSend<{ path: string }>('POST', routes.worktreeCreate, { path: target.path, branch: branch || sessionBranch(), ...(base ? { base } : {}) })
        createdWorktree.current = { from: target.id, base: baseShown, branch, path }
      }
      setStep('Démarrage de la session…')
      const attachments = await Promise.all(files.filter((item) => isImageFile(item.file)).map(imagePayload))
      const others = await Promise.all(files.filter((item) => !isImageFile(item.file)).map(filePayload))
      const { id } = await apiSend<{ id: string }>('POST', '/sessions', {
        projectId: target.id,
        prompt: textWithLinks(text, links),
        origin: { kind: 'studio-chat' },
        autoClose: false,
        ...(defaults ? { permissionMode: effectiveMode } : {}),
        ...(attachments.length ? { attachments } : {}),
        ...(others.length ? { files: others } : {}),
        ...(pickedProvider ? { provider: pickedProvider } : {}),
        ...(chosen ? { model: chosen.id } : {}),
        ...(chosen && chosenEffort ? { effort: chosenEffort } : {}),
        ...(inWorktree && createdWorktree.current ? { workspace: { kind: 'path', path: createdWorktree.current.path } } : {}),
      })
      return { id, projectId: target.id }
    },
    onSuccess: ({ id, projectId: launchedIn }) => {
      const remembered: Remembered = { projectId: launchedIn, providerId: pickedProvider, model: chosen?.id ?? '', effort: chosenEffort, mode: effectiveMode, worktree }
      writeStored(STORAGE_KEY, JSON.stringify(remembered))
      void queryClient.invalidateQueries({ queryKey: queryKeys.projects })
      void queryClient.invalidateQueries({ queryKey: f1Keys.githubRepos })
      openSessionInWorkspace(id)
      void navigate({ to: '/sessions/$id', params: { id }, replace: true })
    },
  })

  const pickProject = (id: string) => {
    setProjectId(id)
    setBase('')
    setBranchName('')
  }
  const launching = start.isPending || start.isSuccess
  const options = (
    <div className="flex flex-wrap items-center gap-1 px-4 max-md:px-2 min-[900px]:px-5">
      <Popover
        label="Projet"
        sheet
        trigger={
          <>
            <Icon name="github" size={14} className="shrink-0" />
            <span className="truncate">{chosenProject?.name ?? (projectValue.slice(REPO_PREFIX.length) || 'Choisir un projet')}</span>
            <Icon name="chevronDown" size={12} className="shrink-0" />
          </>
        }
      >
        {(close) => (
          <>
            <SearchList
              label="Rechercher un projet"
              value={projectValue}
              groups={[
                { items: projects.map((project) => ({ id: project.id, label: project.name })) },
                { title: 'GitHub, cloné au premier envoi', items: newRepos.map((repo) => ({ id: REPO_PREFIX + repo.nameWithOwner, label: repo.nameWithOwner, ...(repo.isPrivate ? { hint: 'privé' } : {}) })) },
              ]}
              onPick={(id) => {
                pickProject(id)
                close()
              }}
            />
            {repos.isError ? <p className="px-2 py-1 text-xs text-err">GitHub indisponible : {repos.error.message}</p> : null}
            <BrowseButton
              className="mt-1 w-full"
              onPick={(path) =>
                void apiSend<Project>('POST', '/projects', { path })
                  .then(async (added) => {
                    await queryClient.invalidateQueries({ queryKey: queryKeys.projects })
                    pickProject(added.id)
                    close()
                  })
                  .catch((error: unknown) => showToast(error instanceof Error ? error.message : 'Dossier refusé'))
              }
            />
          </>
        )}
      </Popover>
      <Popover
        label="Worktree et branches"
        sheet
        trigger={
          <>
            <Icon name={inWorktree ? 'worktree' : 'branch'} size={14} className="shrink-0" />
            <span className="shrink-0">{inWorktree ? 'Worktree' : 'Dossier du projet'}</span>
            {inWorktree && (branch || base) ? <span className="truncate text-ink-faint">{branch || base}</span> : null}
            <Icon name="chevronDown" size={12} className="shrink-0" />
          </>
        }
      >
        {(close) => (
          <>
            <div className="flex items-center gap-2 pl-2 text-xs text-ink">
              <span className="flex-1">Nouveau worktree</span>
              <Switch label="Nouveau worktree" checked={inWorktree} disabled={!canWorktree} onChange={setWorktree} />
            </div>
            {!canWorktree ? <p className={LABEL}>Ce dossier n'est pas un dépôt git.</p> : null}
            {canWorktree && !worktree ? <p className={LABEL}>L'agent travaille directement dans le dossier du projet.</p> : null}
            {inWorktree ? (
              <label className="block pb-1">
                <span className={`block ${LABEL}`}>Nom de la branche (facultatif)</span>
                <TextInput className="w-full text-xs" placeholder="session/date-heure" autoCapitalize="none" spellCheck={false} value={branchName} onChange={(event) => setBranchName(event.target.value)} />
              </label>
            ) : null}
            {inWorktree && branchExists ? (
              <p role="status" className="px-2 pb-1 text-[11px] text-warn">
                Cette branche existe déjà : elle sera reprise telle quelle, sans branche de départ.
              </p>
            ) : null}
            {inWorktree && branches && !branchExists ? (
              <>
                <div className={LABEL}>Branche de départ</div>
                <SearchList
                  label="Rechercher une branche"
                  value={baseShown}
                  groups={[{ items: [...new Set([defaultBase, ...branches.branches])].filter(Boolean).map((name) => ({ id: name, label: name, ...(name === branches.defaultBranch ? { hint: 'à jour de GitHub' } : {}) })) }]}
                  onPick={(name) => {
                    setBase(name === defaultBase ? '' : name)
                    close()
                  }}
                />
              </>
            ) : null}
          </>
        )}
      </Popover>
      {offered.length > 1 ? (
        <Popover
          label="Permissions"
          sheet
          trigger={
            <>
              <Icon name="shield" size={14} className="shrink-0" />
              <span className="truncate">{MODE_LABELS[effectiveMode]}</span>
              <Icon name="chevronDown" size={12} className="shrink-0" />
            </>
          }
        >
          {(close) =>
            offered.map((value) => (
              <PopoverItem
                key={value}
                label={MODE_LABELS[value]}
                selected={value === effectiveMode}
                onClick={() => {
                  setMode(value)
                  close()
                }}
              />
            ))
          }
        </Popover>
      ) : null}
      <div className="ml-auto min-w-0">
        <ModelEffortPicker
          variant="quiet"
          choices={catalog}
          modelId={chosen?.id ?? null}
          fallbackLabel={pickedProvider ? providerTitle(pickedProvider) : 'Modèle par défaut'}
          efforts={chosen?.efforts ?? []}
          effort={chosenEffort}
          allowDefault
          onChangeModel={(id) => {
            setModel(id)
            setEffort(catalog.find((choice) => choice.id === id)?.defaultEffort ?? '')
          }}
          onChangeEffort={setEffort}
          onRefresh={() => refreshModels.mutate()}
          refreshing={refreshModels.isPending}
          header={
            <div className="mb-2 border-b border-line pb-2">
              <div className="flex justify-between px-1 pb-1 text-[10px] text-ink-faint uppercase">
                Fournisseur
                {used !== null ? <span className="normal-case">quota {percentLabel(used)} utilisé</span> : null}
              </div>
              <PillChoices
                value={pickedProvider}
                choices={[
                  { id: '', label: 'Par défaut' },
                  ...usable.map((provider) => ({
                    id: provider.id,
                    label: providerTitle(provider.id),
                    blocked: provider.unavailableReason ?? (provider.cooldownUntil ? `En pause jusqu'à ${provider.cooldownUntil}` : null),
                  })),
                ]}
                onChange={(id) => {
                  setProviderId(id)
                  setModel('')
                  setEffort('')
                }}
              />
              {defaults?.permissionNote ? <p className="px-1 pt-1.5 text-[11px] text-ink-muted">{defaults.permissionNote}</p> : null}
            </div>
          }
        />
      </div>
    </div>
  )
  return (
    <div className="mx-auto flex w-full max-w-[760px] flex-1 flex-col max-md:min-h-0 max-md:overflow-y-auto md:min-h-full md:justify-center md:pb-[12vh]">
      {mobile ? (
        <Link to="/sessions" className={`${BUTTON_ICON} size-11 self-start`} aria-label="Retour aux sessions" title="Retour aux sessions">
          <Icon name="chevronLeft" size={20} />
        </Link>
      ) : null}
      {launching ? (
        <ul className="space-y-3 px-4 pb-4 max-md:mt-auto min-[900px]:px-5">
          <UserBubble text={sending} />
          <li role="status" className="flex items-center gap-2 text-xs text-ink-muted">
            <span aria-hidden="true" className="size-3 animate-spin rounded-full border-[1.5px] border-line-strong border-t-accent" />
            {step}
          </li>
        </ul>
      ) : (
        <div className="flex items-center gap-3 px-5 pb-3 max-md:flex-1 max-md:flex-col max-md:justify-center">
          <img src={`${import.meta.env.BASE_URL}favicon.svg`} alt="" width={32} height={32} className="[image-rendering:pixelated]" />
          <h1 className="text-2xl font-medium tracking-tight text-ink">Nouvelle conversation</h1>
        </div>
      )}
      {start.error ? (
        <div role="alert" className="mx-4 mb-2 flex items-center gap-3 rounded-md border border-err/50 bg-err/10 px-3 py-2 text-xs text-err min-[900px]:mx-5">
          <span className="min-w-0 flex-1">{start.error.message}</span>
          <Button variant="bare" type="submit" form={FORM_ID} className="shrink-0 underline pointer-coarse:min-h-11">
            Réessayer
          </Button>
        </div>
      ) : null}
      {mobile && !launching ? options : null}
      <Composer
        formId={FORM_ID}
        draftKey={NEW_SESSION_DRAFT}
        label="Premier message"
        placeholder="Décrivez une tâche ou posez une question"
        tall
        disabled={launching}
        sendDisabled={!projectValue || settling}
        commands={commands}
        filesOwner={chosenProject ? `/projects/${encodeURIComponent(chosenProject.id)}` : null}
        onSend={(message) => {
          setSending(textWithLinks([message.text, ...message.files.map((item) => `📎 ${item.file.name}`)].filter(Boolean).join('\n'), message.links))
          return start.mutateAsync(message)
        }}
      />
      {!mobile && !launching ? options : null}
    </div>
  )
}
