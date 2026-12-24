import { useProviders } from '../../api/f1queries'
import { Button } from '../../components/ui/Button'
import { Select, TextArea, TextInput } from '../../components/ui/Fields'
import { CLAUDE_ALIASES, tierLabel } from '../../api/types/settings'
import { createContext, useContext, useState, type Dispatch, type FormEvent, type ReactNode, type SetStateAction } from 'react'
import { ApiError, ApiValidationError, fieldErrors, isMissing } from '../../api/http'
import { PROVIDER_KINDS, PROVIDER_ROLES, type ProviderSettings, type ProviderView } from '../../api/types/providers'
import { H3 } from '../../components/ui/classes'
import { Pill } from '../../components/ui/Pill'
import { formatDateTime } from '../../lib/format'
import {
  DEFAULT_AUTO,
  DEFAULT_CLAUDE,
  draftToPut,
  isDirty,
  isSecretRow,
  modelTiers,
  moveItem,
  newEnv,
  newEnvFrom,
  newProvider,
  newRule,
  providerIdProblem,
  removeAt,
  removeProvider,
  viewToDraft,
  type EnvDraft,
  type EnvFromDraft,
  type ProviderDraft,
  type ProvidersDraft,
  type RuleDraft,
} from './providersDraft'
import { ChainEditor, ChipInput, ChipSelect, Errors, FIELD, SELECT_FIELD, TOUCH } from './providersParts'
import { useCatalogTemplates, useClearCooldown, useModels, useSaveProviders } from './queries'
import { SectionFooter, SectionShell, useReportDirty } from './settingsParts'
import { RoutePreviewPanel } from './RoutePreviewPanel'
import { Skeleton } from '../../components/ui/Skeleton'

const SECRET_NOTE = 'Les clés se saisissent uniquement depuis le PC du daemon'
const EXEC_NOTE = 'Le programme, les arguments, les variables et les fournisseurs se modifient uniquement depuis le PC du daemon'
const ENV_FROM_HINT = 'Les jetons se lisent dans une variable d’environnement du daemon : indiquez son nom, jamais sa valeur.'
const LABEL = 'flex flex-col gap-1 text-xs text-ink-muted'

/** Exact-path errors (`fieldErrors` also matches a path by its tail, which `default` must not do). */
function errorsAt(error: unknown, path: string): string[] {
  return error instanceof ApiValidationError ? (error.byPath().get(path) ?? []) : []
}

function EnvRow({
  env,
  index,
  providerId,
  writable,
  errors,
  onChange,
  onRemove,
}: {
  env: EnvDraft
  index: number
  providerId: string
  writable: boolean
  errors: string[]
  onChange: (patch: Partial<EnvDraft>) => void
  onRemove: () => void
}) {
  const secret = isSecretRow(env)
  const n = index + 1
  return (
    <li className="flex flex-col gap-1.5 rounded-md border border-line p-2 md:grid md:grid-cols-[minmax(0,1fr)_minmax(0,2fr)_auto] md:items-start md:gap-2">
      <TextInput
        className={FIELD}
        aria-label={`Nom de la variable ${n} de ${providerId}`}
        placeholder="NOM"
        value={env.name}
        readOnly={env.existing}
        onChange={(event) => onChange({ name: event.target.value })}
      />
      <div className="min-w-0">
        {secret && !writable ? (
          <p className="flex min-h-11 flex-wrap items-center gap-2 text-xs md:min-h-0 md:py-1.5">
            <Pill tone={env.stored ? 'ok' : 'muted'}>{env.stored ? 'définie' : 'non définie'}</Pill>
            <span className="text-ink-faint">{SECRET_NOTE}</span>
          </p>
        ) : (
          <TextInput
            className={FIELD}
            type={secret ? 'password' : 'text'}
            autoComplete="off"
            aria-label={`Valeur de la variable ${n} de ${providerId}`}
            placeholder={secret && env.stored ? 'définie' : 'valeur'}
            value={env.value}
            readOnly={!writable}
            onChange={(event) => onChange({ value: event.target.value })}
          />
        )}
        <Errors messages={errors} />
      </div>
      {writable ? (
        <Button className={TOUCH} aria-label={`Retirer la variable ${n} de ${providerId}`} onClick={onRemove}>
          Retirer
        </Button>
      ) : null}
    </li>
  )
}

function EnvFromRow({
  link,
  index,
  providerId,
  writable,
  errors,
  onChange,
  onRemove,
}: {
  link: EnvFromDraft
  index: number
  providerId: string
  writable: boolean
  errors: string[]
  onChange: (patch: Partial<EnvFromDraft>) => void
  onRemove: () => void
}) {
  const n = index + 1
  return (
    <li className="flex flex-col gap-1.5 rounded-md border border-line p-2 md:grid md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto] md:items-start md:gap-2">
      <TextInput
        className={FIELD}
        aria-label={`Variable de l’agent ${n} de ${providerId}`}
        placeholder="ANTHROPIC_AUTH_TOKEN"
        value={link.name}
        readOnly={!writable}
        onChange={(event) => onChange({ name: event.target.value })}
      />
      <div className="min-w-0">
        <TextInput
          className={FIELD}
          aria-label={`Variable du daemon ${n} de ${providerId}`}
          placeholder="FREE_LLM_KEY"
          value={link.source}
          readOnly={!writable}
          onChange={(event) => onChange({ source: event.target.value, defined: false })}
        />
        {writable && link.source.trim() !== '' ? <Pill tone={link.defined ? 'ok' : 'muted'}>{link.defined ? 'définie dans le daemon' : 'non définie dans le daemon'}</Pill> : null}
        <Errors messages={errors} />
      </div>
      {writable ? (
        <Button className={TOUCH} aria-label={`Retirer la variable du daemon ${n} de ${providerId}`} onClick={onRemove}>
          Retirer
        </Button>
      ) : null}
    </li>
  )
}

function ProviderBlock({
  provider,
  view,
  settings,
  error,
  onChange,
  onRemove,
}: {
  provider: ProviderDraft
  view: ProviderView | undefined
  settings: ProviderSettings
  error: unknown
  onChange: (patch: Partial<ProviderDraft>) => void
  onRemove: () => void
}) {
  const clear = useClearCooldown()
  const id = provider.id
  const writable = settings.secretsWritable
  const at = (suffix: string) => errorsAt(error, `providers.${id}.${suffix}`)
  const setEnv = (key: number, patch: Partial<EnvDraft>) => onChange({ env: provider.env.map((row) => (row.key === key ? { ...row, ...patch } : row)) })
  return (
    <div className="flex min-w-0 flex-col gap-3 rounded-card border border-line p-3" role="group" aria-label={`Fournisseur ${id}`}>
      <div className="flex flex-wrap items-center gap-2">
        <h4 className="min-w-0 break-all text-sm font-semibold text-ink">{id}</h4>
        {view ? (
          <>
            {view.found ? <Pill tone="ok" dot>{`programme trouvé${view.version ? ` · ${view.version}` : ''}`}</Pill> : <Pill tone="warn" dot>programme introuvable</Pill>}
            {view.onSubscription ? <Pill tone="accent">abonnement</Pill> : null}
            {view.cooldownUntil ? <Pill tone="warn">{`en pause jusqu’à ${formatDateTime(view.cooldownUntil)}`}</Pill> : view.unavailableReason ? <Pill tone="muted">{view.unavailableReason}</Pill> : null}
          </>
        ) : (
          <Pill tone="muted">nouveau (non enregistré)</Pill>
        )}
        {view?.cooldownUntil ? (
          <Button className={TOUCH} disabled={clear.isPending} onClick={() => {
              if (window.confirm(`Lever la pause de ${id} ? Le prochain appel pourra l’utiliser tout de suite.`)) clear.mutate(id)
            }}>
            Lever la pause
          </Button>
        ) : null}
        {!provider.builtin && writable ? (
          <Button variant="danger" className="min-h-11 md:min-h-0 md:ml-auto" aria-label={`Retirer le fournisseur ${id}`} onClick={onRemove}>
            Retirer
          </Button>
        ) : null}
      </div>
      {clear.error instanceof Error ? <Errors messages={[clear.error.message]} /> : null}
      <Errors messages={[...at('id')]} />
      <div className="grid gap-3 md:grid-cols-2">
        <label className={LABEL}>
          Runner
          {provider.id === 'claude' ? (
            <TextInput className={FIELD} aria-label={`Runner de ${id}`} value="claude" readOnly />
          ) : (
            <Select className={SELECT_FIELD} aria-label={`Runner de ${id}`} disabled={!writable} value={provider.runner} onChange={(event) => onChange({ runner: event.target.value })}>
              <option value="">(aucun)</option>
              {[...settings.runners, ...(provider.runner !== '' && !settings.runners.includes(provider.runner) ? [provider.runner] : [])].map((runner) => (
                <option key={runner} value={runner}>
                  {runner}
                </option>
              ))}
            </Select>
          )}
          <Errors messages={at('runner')} />
        </label>
        <label className={LABEL}>
          Programme (optionnel)
          <TextInput className={FIELD} aria-label={`Programme de ${id}`} readOnly={!writable} value={provider.program} onChange={(event) => onChange({ program: event.target.value })} />
          <Errors messages={at('program')} />
        </label>
        <label className={`${LABEL} md:col-span-2`}>
          Arguments (un par ligne)
          <TextArea className={`${FIELD} h-16 font-mono`} aria-label={`Arguments de ${id}`} readOnly={!writable} value={provider.args} onChange={(event) => onChange({ args: event.target.value })} />
          <Errors messages={at('args')} />
        </label>
      </div>
      <fieldset className="min-w-0">
        <legend className={`${H3} mb-1.5`}>Modèles par tier (vide = non mappé)</legend>
        <div className="grid gap-3 md:grid-cols-2">
          {modelTiers(provider, settings.tiers).map((tier) => (
            <label key={tier} className={LABEL}>
              {tierLabel(tier)}
              <TextInput
                className={FIELD}
                placeholder={provider.builtin && id === 'claude' ? CLAUDE_ALIASES[tier] : undefined}
                aria-label={`Modèle ${tier} de ${id}`}
                value={provider.models[tier] ?? ''}
                onChange={(event) => onChange({ models: { ...provider.models, [tier]: event.target.value } })}
              />
              <Errors messages={at(`models.${tier}`)} />
            </label>
          ))}
        </div>
      </fieldset>
      <fieldset className="min-w-0">
        <legend className={`${H3} mb-1.5`}>Variables d’environnement</legend>
        {provider.env.length === 0 ? <p className="mb-1.5 text-xs text-ink-faint">Aucune variable.</p> : null}
        <ul className="mb-2 flex flex-col gap-2">
          {provider.env.map((env, index) => (
            <EnvRow
              key={env.key}
              env={env}
              index={index}
              providerId={id}
              writable={writable}
              errors={at(`env.${env.name.trim()}`)}
              onChange={(patch) => setEnv(env.key, patch)}
              onRemove={() => onChange({ env: provider.env.filter((row) => row.key !== env.key) })}
            />
          ))}
        </ul>
        {writable ? (
          <Button className={TOUCH} onClick={() => onChange({ env: [...provider.env, newEnv()] })}>
            Ajouter une variable
          </Button>
        ) : null}
      </fieldset>
      <fieldset className="min-w-0">
        <legend className={`${H3} mb-1.5`}>Variables lues dans l’environnement du daemon</legend>
        <p className="mb-1.5 text-xs text-ink-faint">{ENV_FROM_HINT}</p>
        <ul className="mb-2 flex flex-col gap-2">
          {provider.envFrom.map((link, index) => (
            <EnvFromRow
              key={link.key}
              link={link}
              index={index}
              providerId={id}
              writable={writable}
              errors={at(`envFrom.${link.name.trim()}`)}
              onChange={(change) => onChange({ envFrom: provider.envFrom.map((row) => (row.key === link.key ? { ...row, ...change } : row)) })}
              onRemove={() => onChange({ envFrom: provider.envFrom.filter((row) => row.key !== link.key) })}
            />
          ))}
        </ul>
        {writable ? (
          <Button className={TOUCH} onClick={() => onChange({ envFrom: [...provider.envFrom, newEnvFrom()] })}>
            Ajouter une variable du daemon
          </Button>
        ) : null}
      </fieldset>
    </div>
  )
}

function RuleBlock({
  rule,
  index,
  count,
  providerIds,
  settings,
  templateIds,
  stageIds,
  error,
  onChange,
  onMove,
  onRemove,
}: {
  rule: RuleDraft
  index: number
  count: number
  providerIds: string[]
  settings: ProviderSettings
  templateIds: string[]
  stageIds: string[]
  error: unknown
  onChange: (patch: Partial<RuleDraft>) => void
  onMove: (delta: -1 | 1) => void
  onRemove: () => void
}) {
  const n = index + 1
  const at = (suffix: string) => fieldErrors(error, `routing.rules.${index}.${suffix}`)
  return (
    <li className="flex min-w-0 flex-col gap-3 rounded-card border border-line p-3" aria-label={`Règle ${n}`}>
      <div className="flex flex-wrap items-end gap-2">
        <label className={`${LABEL} min-w-0 flex-1 basis-48`}>
          Nom de la règle {n}
          <TextInput className={FIELD} value={rule.name} onChange={(event) => onChange({ name: event.target.value })} />
          <Errors messages={at('name')} />
        </label>
        <Button className={TOUCH} aria-label={`Monter la règle ${n}`} disabled={index === 0} onClick={() => onMove(-1)}>
          ↑
        </Button>
        <Button className={TOUCH} aria-label={`Descendre la règle ${n}`} disabled={index === count - 1} onClick={() => onMove(1)}>
          ↓
        </Button>
        <Button className={TOUCH} aria-label={`Retirer la règle ${n}`} onClick={onRemove}>
          Retirer
        </Button>
      </div>
      <fieldset className="grid min-w-0 gap-3 md:grid-cols-2">
        <legend className={`${H3} mb-1.5`}>Conditions (vide = non appliquée)</legend>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-ink-muted">Rôles</span>
          <ChipSelect label={`Rôles de la règle ${n}`} options={PROVIDER_ROLES} value={rule.roles} free onChange={(roles) => onChange({ roles })} />
          <Errors messages={at('when.roles')} />
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-ink-muted">Tiers</span>
          <ChipSelect label={`Tiers de la règle ${n}`} options={settings.tiers} labelOf={tierLabel} value={rule.tiers} onChange={(tiers) => onChange({ tiers })} />
          <Errors messages={at('when.tiers')} />
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-ink-muted">Natures</span>
          <ChipSelect label={`Natures de la règle ${n}`} options={PROVIDER_KINDS} value={rule.kinds} onChange={(kinds) => onChange({ kinds: PROVIDER_KINDS.filter((kind) => kinds.includes(kind)) })} />
          <Errors messages={at('when.kinds')} />
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-ink-muted">Templates</span>
          <ChipInput label={`Templates de la règle ${n}`} value={rule.templates} suggestions={templateIds} onChange={(templates) => onChange({ templates })} />
          <Errors messages={at('when.templates')} />
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-ink-muted">Étapes (stages)</span>
          <ChipInput label={`Stages de la règle ${n}`} value={rule.stages} suggestions={stageIds} onChange={(stages) => onChange({ stages })} />
          <Errors messages={at('when.stages')} />
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-ink-muted">Mots-clés du prompt</span>
          <ChipInput label={`Mots-clés de la règle ${n}`} value={rule.keywords} onChange={(keywords) => onChange({ keywords })} />
          <Errors messages={at('when.keywords')} />
        </div>
        <label className={LABEL}>
          Prompt : minimum de caractères
          <TextInput
            className={FIELD}
            type="number"
            inputMode="numeric"
            min={0}
            aria-label={`Minimum de caractères de la règle ${n}`}
            value={rule.minChars}
            onChange={(event) => onChange({ minChars: event.target.value })}
          />
          <Errors messages={at('when.min_prompt_chars')} />
        </label>
        <label className={LABEL}>
          Prompt : maximum de caractères
          <TextInput
            className={FIELD}
            type="number"
            inputMode="numeric"
            min={0}
            aria-label={`Maximum de caractères de la règle ${n}`}
            value={rule.maxChars}
            onChange={(event) => onChange({ maxChars: event.target.value })}
          />
          <Errors messages={at('when.max_prompt_chars')} />
        </label>
        <Errors messages={at('when')} />
      </fieldset>
      <div className="flex min-w-0 flex-col gap-1">
        <span className="text-xs text-ink-muted">Fournisseurs à utiliser (dans l’ordre)</span>
        <ChainEditor label={`Chaîne de la règle ${n}`} chain={rule.use} candidates={providerIds} onChange={(use) => onChange({ use })} />
        <Errors messages={at('use')} />
      </div>
    </li>
  )
}

/** The providers draft and its save, shared by the « Fournisseurs » and « Routage » sections (one `PUT`). */
interface ProvidersState {
  settings: ProviderSettings
  draft: ProvidersDraft
  setDraft: Dispatch<SetStateAction<ProvidersDraft>>
  save: ReturnType<typeof useSaveProviders>
  dirty: boolean
  submit: (event: FormEvent) => void
  cancel: () => void
}

const ProvidersContext = createContext<ProvidersState | null>(null)

function useProvidersState(): ProvidersState {
  const state = useContext(ProvidersContext)
  if (!state) throw new Error('ProvidersProvider manquant')
  return state
}

function ProvidersLoaded({ settings, children }: { settings: ProviderSettings; children: ReactNode }) {
  const save = useSaveProviders()
  const [draft, setDraft] = useState<ProvidersDraft>(() => viewToDraft(settings))
  const state: ProvidersState = {
    settings,
    draft,
    setDraft,
    save,
    dirty: isDirty(draft, settings),
    submit: (event) => {
      event.preventDefault()
      save.mutate(draftToPut(draft, settings.secretsWritable), { onSuccess: (saved) => setDraft(viewToDraft(saved)) })
    },
    cancel: () => setDraft(viewToDraft(settings)),
  }
  return <ProvidersContext.Provider value={state}>{children}</ProvidersContext.Provider>
}

/** Loads `GET /settings/providers` once for both sections; a missing route or an error shows one line instead. */
export function ProvidersProvider({ children }: { children: ReactNode }) {
  const query = useProviders()
  const error = query.error
  if (query.isError) {
    return isMissing(error) ? (
      <p className="text-xs text-ink-faint" data-testid="providers-unsupported">
        Le daemon ne gère pas encore les fournisseurs (mise à jour requise)
      </p>
    ) : (
      <p className="text-xs text-err" role="alert">
        Fournisseurs : {error instanceof ApiError || error instanceof Error ? error.message : 'erreur'}
      </p>
    )
  }
  if (query.data === undefined) return <Skeleton label="Fournisseurs : chargement…" />
  return <ProvidersLoaded settings={query.data}>{children}</ProvidersLoaded>
}

function ProvidersFooter() {
  const { dirty, save, cancel } = useProvidersState()
  useReportDirty(dirty)
  return <SectionFooter dirty={dirty} pending={save.isPending} error={save.error} saved={save.data ? { reloadRequired: false, changed: true } : undefined} onCancel={cancel} />
}

/** « Fournisseurs »: the agents' backends, their models per tier, pauses and a routing preview. */
export function ProvidersSection() {
  const { settings, draft, setDraft, save, submit } = useProvidersState()
  const [newId, setNewId] = useState('')
  const [newRunner, setNewRunner] = useState(settings.runners[0] ?? '')
  const [idProblem, setIdProblem] = useState<string | null>(null)
  const providerIds = draft.providers.map((provider) => provider.id)
  const setProvider = (key: number, change: Partial<ProviderDraft>) =>
    setDraft((current) => ({ ...current, providers: current.providers.map((provider) => (provider.key === key ? { ...provider, ...change } : provider)) }))

  function addProvider() {
    const problem = providerIdProblem(newId, providerIds)
    setIdProblem(problem)
    if (problem !== null) return
    setDraft((current) => ({ ...current, providers: [...current.providers, newProvider(newId, newRunner)] }))
    setNewId('')
  }

  const defaultOptions = providerIds.filter((id) => id !== 'claude')
  return (
    <>
      <form onSubmit={submit} className="flex flex-col gap-6" aria-label="Fournisseurs">
        <section className="flex flex-col gap-3" aria-label="Liste des fournisseurs">
          {draft.providers.map((provider) => (
            <ProviderBlock
              key={provider.key}
              provider={provider}
              view={settings.providers.find((view) => view.id === provider.id)}
              settings={settings}
              error={save.error}
              onChange={(change) => setProvider(provider.key, change)}
              onRemove={() => setDraft((current) => removeProvider(current, provider.id))}
            />
          ))}
          {settings.secretsWritable ? (
            <div className="flex flex-col gap-2 rounded-card border border-dashed border-line p-3 md:flex-row md:items-end">
              <label className={`${LABEL} md:flex-1`}>
                Identifiant du nouveau fournisseur
                <TextInput className={FIELD} value={newId} onChange={(event) => setNewId(event.target.value)} />
              </label>
              <label className={LABEL}>
                Runner du nouveau fournisseur
                <Select className={SELECT_FIELD} value={newRunner} onChange={(event) => setNewRunner(event.target.value)}>
                  {settings.runners.map((runner) => (
                    <option key={runner} value={runner}>
                      {runner}
                    </option>
                  ))}
                </Select>
              </label>
              <Button className={TOUCH} onClick={addProvider}>
                Ajouter un fournisseur
              </Button>
            </div>
          ) : null}
          <Errors messages={idProblem === null ? [] : [idProblem]} />
          {!settings.secretsWritable ? <p className="text-xs text-ink-faint">{`${SECRET_NOTE}. ${EXEC_NOTE}.`}</p> : null}
        </section>

        <section className="flex flex-col gap-2" aria-label="Choix du fournisseur par défaut">
          <h3 className={H3}>Fournisseur par défaut</h3>
          <label className={LABEL}>
            Fournisseur par défaut
            <Select className={`${SELECT_FIELD} md:max-w-sm`} value={draft.default} onChange={(event) => setDraft((current) => ({ ...current, default: event.target.value }))}>
              <option value={DEFAULT_CLAUDE}>(claude)</option>
              {defaultOptions.map((id) => (
                <option key={id} value={id}>
                  {id}
                </option>
              ))}
              <option value={DEFAULT_AUTO}>auto — choisi par la matrice</option>
            </Select>
          </label>
          <Errors messages={errorsAt(save.error, 'default')} />
        </section>
        <ProvidersFooter />
      </form>
      <RoutePreviewPanel settings={settings} />
    </>
  )
}

/** « Routage »: which provider each kind of call uses (default chain, rules, thresholds). */
export function RoutingMatrixSection() {
  const { settings, draft, setDraft, save, submit } = useProvidersState()
  const templateIds = (useCatalogTemplates().data ?? []).map((template) => template.id)
  const stageIds = useModels().data?.stages ?? []
  const providerIds = draft.providers.map((provider) => provider.id)
  const patch = (next: Partial<ProvidersDraft>) => setDraft((current) => ({ ...current, ...next }))
  const setRule = (key: number, change: Partial<RuleDraft>) =>
    setDraft((current) => ({ ...current, rules: current.rules.map((rule) => (rule.key === key ? { ...rule, ...change } : rule)) }))
  return (
    <form onSubmit={submit} className="flex flex-col gap-6" aria-label="Routage des fournisseurs">
      <section className="flex flex-col gap-3" aria-label="Matrice de routage">
        <h3 className={H3}>Fournisseur selon l’appel</h3>
        <div className="flex min-w-0 flex-col gap-1">
          <span className="text-xs text-ink-muted">Chaîne par défaut (dans l’ordre)</span>
          <ChainEditor label="Chaîne par défaut" chain={draft.chain} candidates={providerIds} onChange={(chain) => patch({ chain })} />
          <Errors messages={fieldErrors(save.error, 'routing.default')} />
        </div>
        <div className="flex flex-col gap-1">
          <span className="text-xs text-ink-muted">Règles (la première qui correspond gagne)</span>
          {draft.rules.length === 0 ? <p className="text-xs text-ink-faint">Aucune règle.</p> : null}
          <ol className="flex flex-col gap-3">
            {draft.rules.map((rule, index) => (
              <RuleBlock
                key={rule.key}
                rule={rule}
                index={index}
                count={draft.rules.length}
                providerIds={providerIds}
                settings={settings}
                templateIds={templateIds}
                stageIds={stageIds}
                error={save.error}
                onChange={(change) => setRule(rule.key, change)}
                onMove={(delta) => setDraft((current) => ({ ...current, rules: moveItem(current.rules, index, delta) }))}
                onRemove={() => setDraft((current) => ({ ...current, rules: removeAt(current.rules, index) }))}
              />
            ))}
          </ol>
          <div>
            <Button className={TOUCH} onClick={() => patch({ rules: [...draft.rules, newRule()] })}>
              Ajouter une règle
            </Button>
          </div>
        </div>
        <div className="grid gap-3 md:grid-cols-2">
          <label className={LABEL}>
            Seuil d’usage de l’abonnement claude (%)
            <span className="text-ink-faint">Au-delà, les appels passent au fournisseur suivant de la chaîne.</span>
            <TextInput className={FIELD} type="number" inputMode="decimal" min={0} max={100} step="any" value={draft.maxPercent} onChange={(event) => patch({ maxPercent: event.target.value })} />
            <Errors messages={fieldErrors(save.error, 'routing.maxUtilization')} />
          </label>
          <label className={LABEL}>
            Pause après échec (minutes)
            <span className="text-ink-faint">Durée pendant laquelle un fournisseur en échec est évité.</span>
            <TextInput className={FIELD} type="number" inputMode="numeric" min={0} value={draft.cooldown} onChange={(event) => patch({ cooldown: event.target.value })} />
            <Errors messages={fieldErrors(save.error, 'routing.cooldownMinutes')} />
          </label>
        </div>
      </section>
        <ProvidersFooter />
    </form>
  )
}

/** The « Fournisseurs » section with its data. */
export function ProvidersPanel() {
  return (
    <SectionShell title="Fournisseurs" description="Les moteurs d’IA que AIDP peut lancer, le modèle utilisé pour chaque niveau (tier) et le fournisseur choisi par défaut.">
      <ProvidersProvider>
        <ProvidersSection />
      </ProvidersProvider>
    </SectionShell>
  )
}
