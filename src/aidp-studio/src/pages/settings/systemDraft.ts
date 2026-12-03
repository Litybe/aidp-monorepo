// « Système »: the `config.yaml` tuning keys, drawn from the JSON of `GET /api/settings/system`.
// Mirrors the Desk card (aidp-desk `settings_system.rs`): same sections, ranges, diff body and texts.

export type Json = unknown
type Obj = Record<string, Json>

/** `GET /api/settings/system`. */
export interface SystemSettings {
  system: Obj
  defaults?: Obj
  /** `{ <path>: { min, max } }` per number. */
  limits?: Obj
  /** The values as written in `config.yaml`, before clamping. */
  stored?: Obj
  unknown?: string[]
}

export const SECTION_TITLES: readonly (readonly [string, string])[] = [
  ['gateway', 'Passerelle'],
  ['programs', 'Programmes externes'],
  ['network', 'Réseau'],
  ['agents', 'Agents et modèles'],
  ['doctor_tuning', 'Doctor'],
  ['memory', 'Mémoire'],
  ['caches', 'Caches'],
]

/** Sections the daemon refuses to change over HTTP: shown, never edited nor sent. */
const READ_ONLY_SECTIONS = ['programs']
/** Fallback for a daemon without `limits`: keys accepted only within 0..=1. */
const RATIO_KEYS = ['doctor_tuning.min_confidence', 'memory.mmr_lambda', 'memory.dedup_similarity']
const RESTART_KEY = 'agents.embedding_model'
const RESTART_SECTION = 'network'
export const REINDEX_KEYS = ['memory.markdown_max_chars', 'memory.markdown_overlap_chars', 'memory.code_max_chars']

export const FIELD_DOCS: Record<string, string> = {
  'gateway.max_live_sessions': 'Sessions actives en même temps; les suivantes sont mises en file.',
  'gateway.read_only_sessions': 'Sessions en mode plan actives en même temps par espace de travail.',
  'gateway.max_open_streams': 'Flux SSE ouverts en même temps.',
  'gateway.agent_job_timeout_minutes': "Minutes max d'un job d'agent natif.",
  'gateway.action_timeout_seconds': "Secondes max d'une action de flow sans limite propre.",
  'gateway.git_push_timeout_seconds': "Secondes max d'une action de flow git push.",
  'gateway.unity_refresh_timeout_seconds': "Secondes max d'une action de flow de rafraîchissement Unity.",
  'programs.git': 'Exécutable git lancé par les outils.',
  'programs.gh': 'Exécutable gh lancé par les outils.',
  'programs.powershell': 'Exécutable PowerShell lancé par les outils.',
  'network.connect_timeout_seconds': 'Délai de connexion des appels HTTP sortants.',
  'network.read_timeout_seconds': 'Délai de lecture des appels HTTP sortants.',
  'network.write_timeout_seconds': "Délai d'écriture des appels HTTP sortants.",
  'network.long_read_timeout_seconds': 'Délai des appels longs (téléchargements de modèles, réponses en flux).',
  'agents.pr_fix_model': 'Modèle des sessions de correction de PR.',
  'agents.distill_model': 'Modèle qui distille les transcriptions en souvenirs.',
  'agents.distill_timeout_seconds': "Secondes max d'une distillation.",
  'agents.hook_deadline_seconds': "Secondes avant qu'un hook mémoire abandonne.",
  'agents.embedding_model': "Modèle d'embedding de la mémoire.",
  'doctor_tuning.max_transient_retries': "Relances automatiques d'un échec transitoire par run (0 : jamais).",
  'doctor_tuning.max_transient_retries_per_ticket': 'Relances automatiques par ticket (0 : jamais).',
  'doctor_tuning.retry_backoff_base_ms': 'Base du délai entre deux relances, en ms.',
  'doctor_tuning.investigation_retry_delay_ms': "Attente avant de relancer une investigation échouée, en ms.",
  'doctor_tuning.max_investigation_failures': "Investigations échouées avant que le doctor abandonne un incident.",
  'doctor_tuning.tick_seconds': 'Secondes entre deux passes du doctor.',
  'doctor_tuning.waiting_external_minutes': "Minutes d'attente d'un tiers avant qu'un flow soit bloqué.",
  'doctor_tuning.min_confidence': "Confiance minimale d'un diagnostic pour agir (0 à 1).",
  'doctor_tuning.unity_heartbeat_stale_seconds': "Âge après lequel le heartbeat de l'éditeur Unity est périmé.",
  'memory.markdown_max_chars': "Caractères d'un morceau Markdown.",
  'memory.markdown_overlap_chars': 'Chevauchement de deux morceaux Markdown (inférieur à la taille).',
  'memory.code_max_chars': "Caractères d'un morceau de code.",
  'memory.max_file_bytes': 'Les fichiers plus gros ne sont pas indexés.',
  'memory.stale_after_days': 'Jours après lesquels un souvenir est signalé périmé.',
  'memory.mmr_lambda': 'Pertinence contre diversité des résultats (0 à 1).',
  'memory.dedup_similarity': 'Similarité au-dessus de laquelle deux souvenirs sont des doublons (0 à 1).',
  'memory.busy_timeout_ms': 'Attente sur une base mémoire verrouillée, en ms.',
  'memory.vector_cache_max_bytes': 'Mémoire occupée par les matrices de vecteurs en cache.',
  'memory.vector_cache_max_matrices': 'Matrices de vecteurs gardées en cache.',
  'memory.vector_cache_idle_minutes': "Minutes d'inactivité avant qu'une matrice soit libérée.",
  'memory.hook_max_chars': 'Caractères injectés par un hook.',
  'memory.hook_k': 'Résultats injectés par un hook.',
  'memory.source_weights': 'Multiplicateur de score par source.',
  'caches.pr_status_ttl_ms': 'Durée de vie du statut des PR, en ms.',
  'caches.pr_rules_ttl_ms': 'Durée de vie des règles de merge des PR, en ms.',
  'caches.squad_ttl_ms': "Durée de vie de la liste des PR de l'équipe, en ms.",
  'caches.worktrees_ttl_seconds': 'Durée de vie de la liste des worktrees, en secondes.',
  'caches.ticket_pr_ttl_seconds': "Durée de vie de la PR d'un ticket, en secondes.",
  'caches.catalog_ttl_seconds': 'Durée de vie des catalogues, en secondes.',
  'caches.memory_ttl_seconds': 'Durée de vie du cache de la mémoire, en secondes.',
  'caches.swr_max_entries': 'Entrées gardées par cache stale-while-revalidate.',
  'caches.template_catalog_refresh_ms': 'Rafraîchissement du catalogue de templates, en ms.',
  'caches.merge_probe_interval_ms': 'Intervalle de la sonde de mergeabilité, en ms.',
}

export type Kind = 'text' | 'integer' | 'float' | 'group' | 'unsupported'

const isObj = (v: Json): v is Obj => typeof v === 'object' && v !== null && !Array.isArray(v)

export function widgetKind(v: Json): Kind {
  if (typeof v === 'string') return 'text'
  if (typeof v === 'number') return Number.isInteger(v) ? 'integer' : 'float'
  return isObj(v) ? 'group' : 'unsupported'
}

export const join = (prefix: string, key: string): string => (prefix === '' ? key : `${prefix}.${key}`)

export function valueAt(v: Json, path: string): Json {
  let cur = v
  for (const key of path.split('.')) {
    if (!isObj(cur)) return undefined
    cur = cur[key]
  }
  return cur
}

/** A copy of `v` with the leaf at `path` replaced. */
export function setAt(v: Obj, path: string, value: Json): Obj {
  const [head, ...rest] = path.split('.') as [string, ...string[]]
  const next = rest.length === 0 ? value : setAt(isObj(v[head]) ? (v[head] as Obj) : {}, rest.join('.'), value)
  return { ...v, [head]: next }
}

/** Strings trimmed, numbers compared as numbers. */
export function sameValue(a: Json, b: Json): boolean {
  if (typeof a === 'string' && typeof b === 'string') return a.trim() === b.trim()
  return a === b
}

/** Only the leaves of `draft` that differ from `base`, nested like the settings; `undefined` when nothing differs. */
export function diffBody(base: Json, draft: Json): Json {
  if (!isObj(draft)) return sameValue(base, draft) ? undefined : draft
  const out: Obj = {}
  for (const [key, value] of Object.entries(draft)) {
    const changed = isObj(base) && key in base ? diffBody(base[key], value) : value
    if (changed !== undefined) out[key] = changed
  }
  return Object.keys(out).length > 0 ? out : undefined
}

const trimStrings = (v: Json): Json =>
  typeof v === 'string' ? v.trim() : isObj(v) ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, trimStrings(x)])) : v

/** The PUT body: trimmed strings, read-only sections left out, only the changed leaves; `null` when nothing changed. */
export function putBody(base: Obj, draft: Obj): { system: Json } | null {
  const trimmed = trimStrings(draft) as Obj
  const writable = Object.fromEntries(Object.entries(trimmed).filter(([key]) => !READ_ONLY_SECTIONS.includes(key)))
  const diff = diffBody(base, writable)
  return diff === undefined ? null : { system: diff }
}

/** `fresh` (the value now in force) with the leaves of `touched` taken from `draft`. */
export function mergeRefresh(draft: Json, touched: ReadonlySet<string>, fresh: Json, prefix = ''): Json {
  if (!isObj(fresh)) return fresh
  const out: Obj = {}
  for (const [key, value] of Object.entries(fresh)) {
    const path = join(prefix, key)
    const mine = isObj(draft) ? draft[key] : undefined
    out[key] = mine === undefined ? value : touched.has(path) ? mine : mergeRefresh(mine, touched, value, path)
  }
  return out
}

/** Every non-object leaf path of `v`. */
export function leafPaths(v: Json, prefix = ''): string[] {
  if (isObj(v)) return Object.entries(v).flatMap(([key, x]) => leafPaths(x, join(prefix, key)))
  return prefix === '' ? [] : [prefix]
}

/** Leaves of `draft` that differ from `base`. */
export const touchedPaths = (base: Obj, draft: Obj): Set<string> =>
  new Set(leafPaths(draft).filter((path) => !sameValue(valueAt(base, path), valueAt(draft, path))))

/** A change at `path` applies only after a daemon restart. */
export const isRestart = (path: string): boolean => path === RESTART_KEY || path.split('.')[0] === RESTART_SECTION
export const isReadOnly = (path: string): boolean => READ_ONLY_SECTIONS.includes(path.split('.')[0] ?? '')

export function limitAt(limits: Json, path: string): [number, number] | undefined {
  const entry = valueAt(limits, path)
  if (!isObj(entry) || typeof entry['min'] !== 'number' || typeof entry['max'] !== 'number') return undefined
  return [entry['min'], entry['max']]
}

/** The server's limits; without a `limits` object the ratio table; a field absent from `limits` is `0..∞`. */
export function fieldRange(limits: Json, path: string): [number, number] {
  if (isObj(limits)) return limitAt(limits, path) ?? [0, Number.MAX_VALUE]
  return RATIO_KEYS.includes(path) ? [0, 1] : [0, Number.MAX_VALUE]
}

export function rangeText(limits: Json, path: string): string | undefined {
  const range = limitAt(limits, path)
  return range && `plage : ${range[0]} – ${range[1]}`
}

/** The minimum of `path` when the stored number is below it (an older file). */
export function belowMin(limits: Json, path: string, stored: Json): number | undefined {
  const range = limitAt(limits, path)
  return range && typeof stored === 'number' && stored < range[0] ? range[0] : undefined
}

/**
 * Integer or float input. JSON cannot tell `1.0` from `1`, so a whole number is a float when its default is not
 * whole, its range tops out at 1 (a ratio) or it is a source weight.
 */
export function fieldKind(path: string, current: Json, defaults: Json, limits: Json): Kind {
  const kind = widgetKind(current)
  if (kind !== 'integer') return kind
  const fallback = valueAt(defaults, path)
  const top = fieldRange(limits, path)[1]
  const ratio = top <= 1 || path.startsWith('memory.source_weights.')
  return ratio || (typeof fallback === 'number' && !Number.isInteger(fallback)) ? 'float' : 'integer'
}

/** `path -> message` for validation messages written `path: message`. */
export function fieldIssues(errors: readonly string[]): Map<string, string> {
  const map = new Map<string, string>()
  for (const error of errors) {
    const at = error.indexOf(': ')
    const path = error.slice(0, at)
    if (at > 0 && !path.includes(' ')) map.set(path, error.slice(at + 2))
  }
  return map
}

export const unknownLine = (keys: readonly string[] | undefined): string | undefined =>
  keys && keys.length > 0 ? `Clés inconnues dans config.yaml (ignorées) : ${keys.join(', ')}` : undefined

/** Plain label for a key without French doc: `max_live_sessions` gives « Max live sessions ». */
export const humanize = (key: string): string => {
  const text = key.replace(/_/g, ' ')
  return text.charAt(0).toUpperCase() + text.slice(1)
}
