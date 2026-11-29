import type {
  EnvPut,
  ProviderPut,
  ProviderSettings,
  ProviderSettingsPut,
  ProviderView,
  RoutePreviewRequest,
  RoutingRuleView,
  RuleWhen,
} from '../../api/types/providers'

/** Ids the daemon refuses for a provider. */
export const RESERVED_IDS: readonly string[] = ['auto', 'fake', 'default']
/** Value of the default select for « (claude) » (the daemon's `null`). */
export const DEFAULT_CLAUDE = ''
export const DEFAULT_AUTO = 'auto'

export interface EnvDraft {
  key: number
  name: string
  /** Secret as the daemon reports it; a row added here is a secret when its name looks like one. */
  secret: boolean
  /** The row comes from the daemon: its name is fixed. */
  existing: boolean
  /** A secret value is stored daemon-side. */
  stored: boolean
  /** Typed value (always empty for a stored secret until retyped). */
  value: string
}

export interface EnvFromDraft {
  key: number
  /** Variable of the agent process. */
  name: string
  /** Variable of the daemon's environment it is read from. */
  source: string
  /** The daemon's environment holds the source (as last reported). */
  defined: boolean
}

export interface ProviderDraft {
  key: number
  id: string
  builtin: boolean
  runner: string
  program: string
  /** One argument per line. */
  args: string
  models: Record<string, string>
  env: EnvDraft[]
  envFrom: EnvFromDraft[]
}

export interface RuleDraft {
  key: number
  name: string
  roles: string[]
  tiers: string[]
  kinds: string[]
  /** Comma-separated. */
  templates: string
  stages: string
  keywords: string
  minChars: string
  maxChars: string
  use: string[]
}

export interface ProvidersDraft {
  default: string
  providers: ProviderDraft[]
  chain: string[]
  rules: RuleDraft[]
  /** Percentage, 0 to 100. */
  maxPercent: string
  cooldown: string
}

let counter = 0
export const nextKey = (): number => ++counter

const SECRET_NAME = /(token|key|secret|password)/i
/** A variable name the daemon treats as a secret. */
export const looksSecret = (name: string): boolean => SECRET_NAME.test(name)

export const isSecretRow = (env: EnvDraft): boolean => (env.existing ? env.secret : looksSecret(env.name))

export function parseList(text: string): string[] {
  return text
    .split(',')
    .map((item) => item.trim())
    .filter((item) => item !== '')
}

const joinList = (list: string[] | undefined): string => (list ?? []).join(', ')

/** `null` when empty, `NaN` when not a number. */
function parseNumber(text: string): number | null {
  const trimmed = text.trim()
  if (trimmed === '') return null
  return Number(trimmed.replace(',', '.'))
}

const toPercent = (ratio: number | null): string => (ratio === null ? '' : String(Math.round(ratio * 10000) / 100))

export function providerToDraft(view: ProviderView): ProviderDraft {
  return {
    key: nextKey(),
    id: view.id,
    builtin: view.builtin,
    runner: view.runner ?? '',
    program: view.program ?? '',
    args: view.args.join('\n'),
    models: { ...view.models },
    env: view.env.map((env) => ({
      key: nextKey(),
      name: env.name,
      secret: env.secret,
      existing: true,
      stored: env.secret && env.set,
      value: env.secret ? '' : (env.value ?? ''),
    })),
    envFrom: view.envFrom.map((link) => ({ key: nextKey(), name: link.name, source: link.source, defined: link.defined ?? false })),
  }
}

export function ruleToDraft(rule: RoutingRuleView): RuleDraft {
  const when = rule.when
  return {
    key: nextKey(),
    name: rule.name,
    roles: [...(when.roles ?? [])],
    tiers: [...(when.tiers ?? [])],
    kinds: [...(when.kinds ?? [])],
    templates: joinList(when.templates),
    stages: joinList(when.stages),
    keywords: joinList(when.keywords),
    minChars: when.min_prompt_chars == null ? '' : String(when.min_prompt_chars),
    maxChars: when.max_prompt_chars == null ? '' : String(when.max_prompt_chars),
    use: [...rule.use],
  }
}

export function viewToDraft(view: ProviderSettings): ProvidersDraft {
  return {
    default: view.default === null ? DEFAULT_CLAUDE : view.default,
    providers: view.providers.map(providerToDraft),
    chain: [...view.routing.default],
    rules: view.routing.rules.map(ruleToDraft),
    maxPercent: toPercent(view.routing.maxUtilization),
    cooldown: view.routing.cooldownMinutes === null ? '' : String(view.routing.cooldownMinutes),
  }
}

/**
 * The env list the daemon expects: a variable not listed is removed. A secret never carries a value
 * unless one was typed and `secretsWritable`; a stored one that was not retyped is `keep`.
 */
export function envToPut(rows: EnvDraft[], secretsWritable: boolean): EnvPut[] {
  const out: EnvPut[] = []
  for (const row of rows) {
    const name = row.name.trim()
    if (name === '') continue
    if (!secretsWritable) {
      if (row.existing) out.push({ name, keep: true })
      continue
    }
    if (isSecretRow(row)) {
      if (secretsWritable && row.value !== '') out.push({ name, value: row.value })
      else if (row.stored) out.push({ name, keep: true })
    } else {
      out.push({ name, value: row.value })
    }
  }
  return out
}

/** The links the daemon expects: a row with a blank name or source is dropped. */
export function envFromToPut(rows: EnvFromDraft[]): { name: string; source: string }[] {
  return rows
    .map((row) => ({ name: row.name.trim(), source: row.source.trim() }))
    .filter((row) => row.name !== '' && row.source !== '')
}

function providerToPut(draft: ProviderDraft, secretsWritable: boolean): ProviderPut | null {
  const models: Record<string, string> = {}
  for (const [tier, model] of Object.entries(draft.models)) if (model.trim() !== '') models[tier] = model.trim()
  const args = draft.args.split('\n').map((arg) => arg.trim()).filter((arg) => arg !== '')
  const env = envToPut(draft.env, secretsWritable)
  const program = draft.program.trim()
  if (draft.id === 'claude' && Object.keys(models).length === 0 && args.length === 0 && env.length === 0 && draft.envFrom.length === 0 && program === '') return null
  return {
    id: draft.id.trim(),
    runner: draft.id === 'claude' ? 'claude' : draft.runner.trim() === '' ? null : draft.runner.trim(),
    program: program === '' ? null : program,
    ...(secretsWritable ? { args } : {}),
    models,
    env,
    envFrom: envFromToPut(draft.envFrom),
  }
}

/** The conditions of a rule: an empty one is left out of the body. */
export function whenToPut(rule: RuleDraft): RuleWhen {
  const when: RuleWhen = {}
  if (rule.roles.length > 0) when.roles = [...rule.roles]
  if (rule.tiers.length > 0) when.tiers = [...rule.tiers]
  if (rule.kinds.length > 0) when.kinds = [...rule.kinds]
  const templates = parseList(rule.templates)
  const stages = parseList(rule.stages)
  const keywords = parseList(rule.keywords)
  if (templates.length > 0) when.templates = templates
  if (stages.length > 0) when.stages = stages
  if (keywords.length > 0) when.keywords = keywords
  const min = parseNumber(rule.minChars)
  const max = parseNumber(rule.maxChars)
  if (min !== null) when.min_prompt_chars = Number.isFinite(min) ? min : null
  if (max !== null) when.max_prompt_chars = Number.isFinite(max) ? max : null
  return when
}

/** `PUT /settings/providers` body from the draft. */
export function draftToPut(draft: ProvidersDraft, secretsWritable: boolean): ProviderSettingsPut {
  const providers: ProviderPut[] = []
  for (const provider of draft.providers) {
    const put = providerToPut(provider, secretsWritable)
    if (put !== null) providers.push(put)
  }
  const percent = parseNumber(draft.maxPercent)
  const cooldown = parseNumber(draft.cooldown)
  return {
    default: draft.default === DEFAULT_CLAUDE ? null : draft.default,
    providers,
    routing: {
      default: [...draft.chain],
      rules: draft.rules.map((rule) => ({ name: rule.name.trim(), when: whenToPut(rule), use: [...rule.use] })),
      maxUtilization: percent === null || !Number.isFinite(percent) ? null : Math.round(percent * 100) / 10000,
      cooldownMinutes: cooldown === null || !Number.isFinite(cooldown) ? null : cooldown,
    },
  }
}

/** True when saving the draft would change what the daemon holds. */
export function isDirty(draft: ProvidersDraft, view: ProviderSettings): boolean {
  const baseline = draftToPut(viewToDraft(view), view.secretsWritable)
  return JSON.stringify(draftToPut(draft, view.secretsWritable)) !== JSON.stringify(baseline)
}

/** Tiers of the daemon first, then models keys of a hand-written entry that name another tier. */
export function modelTiers(provider: ProviderDraft, tiers: string[]): string[] {
  return [...tiers, ...Object.keys(provider.models).filter((tier) => !tiers.includes(tier))]
}

/* ---- ordered chains ---- */

export function moveItem<T>(list: readonly T[], index: number, delta: -1 | 1): T[] {
  const target = index + delta
  if (index < 0 || index >= list.length || target < 0 || target >= list.length) return [...list]
  const next = [...list]
  const [item] = next.splice(index, 1)
  next.splice(target, 0, item as T)
  return next
}

export const removeAt = <T>(list: readonly T[], index: number): T[] => list.filter((_, at) => at !== index)

/** Appends an id once; an id already in the chain leaves it unchanged. */
export const addToChain = (chain: readonly string[], id: string): string[] => (id === '' || chain.includes(id) ? [...chain] : [...chain, id])

export const toggleValue = (values: readonly string[], value: string): string[] =>
  values.includes(value) ? values.filter((item) => item !== value) : [...values, value]

/* ---- providers ---- */

export function newProvider(id: string, runner: string): ProviderDraft {
  return { key: nextKey(), id: id.trim(), builtin: false, runner, program: '', args: '', models: {}, env: [], envFrom: [] }
}

export function newRule(): RuleDraft {
  return { key: nextKey(), name: '', roles: [], tiers: [], kinds: [], templates: '', stages: '', keywords: '', minChars: '', maxChars: '', use: [] }
}

export function newEnvFrom(): EnvFromDraft {
  return { key: nextKey(), name: '', source: '', defined: false }
}

export function newEnv(): EnvDraft {
  return { key: nextKey(), name: '', secret: false, existing: false, stored: false, value: '' }
}

/** Removes a provider and every reference to it (default, chains). */
export function removeProvider(draft: ProvidersDraft, id: string): ProvidersDraft {
  return {
    ...draft,
    default: draft.default === id ? DEFAULT_CLAUDE : draft.default,
    providers: draft.providers.filter((provider) => provider.id !== id),
    chain: draft.chain.filter((item) => item !== id),
    rules: draft.rules.map((rule) => ({ ...rule, use: rule.use.filter((item) => item !== id) })),
  }
}

/** Why a new provider id cannot be added, or `null`. */
export function providerIdProblem(id: string, existing: readonly string[]): string | null {
  const trimmed = id.trim()
  if (trimmed === '') return 'identifiant requis'
  if (RESERVED_IDS.includes(trimmed)) return `identifiant réservé : ${trimmed}`
  if (existing.includes(trimmed)) return 'identifiant déjà utilisé'
  return null
}

/* ---- preview ---- */

export interface PreviewDraft {
  role: string
  model: string
  kind: string
  template: string
  stage: string
  prompt: string
}

export function previewBody(draft: PreviewDraft): RoutePreviewRequest {
  const body: RoutePreviewRequest = { model: draft.model }
  if (draft.role.trim() !== '') body.role = draft.role.trim()
  if (draft.kind !== '') body.kind = draft.kind
  if (draft.template.trim() !== '') body.template = draft.template.trim()
  if (draft.stage.trim() !== '') body.stage = draft.stage.trim()
  if (draft.prompt !== '') body.prompt = draft.prompt
  return body
}
