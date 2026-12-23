import { Button } from '../../components/ui/Button'
import { Select } from '../../components/ui/Fields'
import { useState, type FormEvent } from 'react'
import { fieldErrors } from '../../api/http'
import { ROUTES, type Route } from '../../api/types/budget'
import { TRACKS, type RoutingRepo, type RoutingRule, type RoutingSettings, type RuleMatch, type Track } from '../../api/types/settings'
import { ChipInput, Errors, SELECT_FIELD, TOUCH } from './providersParts'
import { useCatalogFlows, useCatalogTemplates, useSaveRouting } from './queries'
import { SectionFooter, useReportDirty } from './settingsParts'

const NONE = ''

/** A rule as the form edits it: the two list criteria as chips, the rest kept as it came. */
interface RuleDraft {
  labels: string[]
  keywords: string[]
  service: string
  others: RuleMatch
}

function toDraft(rule: RoutingRule): RuleDraft {
  const { label, labels, keywords, ...others } = rule.match
  return { labels: [...(label === undefined ? [] : [label]), ...(labels ?? [])], keywords: [...(keywords ?? [])], service: rule.service, others }
}

/** The rule the daemon stores: `labels` and `keywords` only when they hold something. */
export function toRule(draft: RuleDraft): RoutingRule {
  const match: RuleMatch = { ...draft.others }
  const labels = draft.labels.map((item) => item.trim()).filter((item) => item !== '')
  const keywords = draft.keywords.map((item) => item.trim()).filter((item) => item !== '')
  if (labels.length > 0) match.labels = labels
  if (keywords.length > 0) match.keywords = keywords
  return { match, service: draft.service.trim() }
}

const describeOthers = (others: RuleMatch): string =>
  Object.entries(others)
    .map(([key, value]) => `${key}: ${String(value)}`)
    .join(' · ')

const FLOW_ROUTE = /-(code|art|map|doc|audio)$/

/** Route a flow id suggests (`game-art` gives `art`), when it ends with a known route. */
export function inferRoute(flowId: string): Route | undefined {
  const found = FLOW_ROUTE.exec(flowId)?.[1]
  return ROUTES.find((route) => route === found)
}

/** Options of a select fed by the catalog, keeping the stored value even when the catalog does not know it. */
function withCurrent(ids: readonly string[], current: string | undefined): string[] {
  return current !== undefined && current !== '' && !ids.includes(current) ? [...ids, current] : [...ids]
}

interface PickProps {
  label: string
  value: string | undefined
  ids: readonly string[]
  empty: string
  onChange: (value: string) => void
}

function Pick({ label, value, ids, empty, onChange }: PickProps) {
  return (
    <Select className={SELECT_FIELD} aria-label={label} value={value ?? NONE} onChange={(event) => onChange(event.target.value)}>
      <option value={NONE}>{empty}</option>
      {withCurrent(ids, value).map((id) => (
        <option key={id} value={id}>
          {id}
        </option>
      ))}
    </Select>
  )
}

const TH = 'px-1 py-1 text-left text-xs font-normal text-ink-muted'

const LABEL_SUGGESTIONS = ROUTES.map((route) => `aidp:${route}`)

/** The two stored forms of a routing, as the form would write them back (to tell whether anything changed). */
const snapshot = (track: string, rules: RuleDraft[], repos: Record<string, RoutingRepo>): string =>
  JSON.stringify({ defaults: track === NONE ? {} : { track }, rules: rules.map(toRule), repos })

/** Which flow handles which issue: labels and keywords to targets, per-target flow, template, route and track, default track. */
export function RoutingForm({ settings }: { settings: RoutingSettings }) {
  const save = useSaveRouting()
  const flowIds = (useCatalogFlows().data ?? []).map((flow) => flow.id)
  const templateIds = (useCatalogTemplates().data ?? []).map((template) => template.id)
  const [track, setTrack] = useState<string>(settings.defaults.track ?? NONE)
  const [rules, setRules] = useState<RuleDraft[]>(() => settings.rules.map(toDraft))
  const [repos, setRepos] = useState<Record<string, RoutingRepo>>(() => structuredClone(settings.repos))
  const [pending, setPending] = useState('')
  const dirty = snapshot(track, rules, repos) !== snapshot(settings.defaults.track ?? NONE, settings.rules.map(toDraft), settings.repos)
  useReportDirty(dirty)

  const current = (): RoutingSettings => ({ defaults: track === NONE ? {} : { track: track as Track }, rules: rules.map(toRule), repos })

  function submit(event: FormEvent) {
    event.preventDefault()
    save.mutate(current())
  }

  function cancel() {
    setTrack(settings.defaults.track ?? NONE)
    setRules(settings.rules.map(toDraft))
    setRepos(structuredClone(settings.repos))
  }

  const targets = Object.keys(repos)
  const usedFlows = new Set(Object.values(repos).map((repo) => repo.flow))
  const missingFlows = flowIds.filter((id) => !usedFlows.has(id))
  const setRule = (index: number, patch: Partial<RuleDraft>) => setRules((list) => list.map((rule, at) => (at === index ? { ...rule, ...patch } : rule)))
  const setField = (name: string, field: keyof RoutingRepo, value: string) =>
    setRepos((list) => {
      const next: Record<string, unknown> = { ...list[name] }
      if (value === NONE) delete next[field]
      else next[field] = value
      return { ...list, [name]: next as RoutingRepo }
    })

  /** Adds one target per flow (named after it) and, when the flow implies a route, the `aidp:<route>` rule that selects it. */
  function addFlows(ids: string[]) {
    const created: Record<string, RoutingRepo> = {}
    const wanted: RuleDraft[] = []
    for (const id of ids) {
      if (id in repos) continue
      const route = inferRoute(id)
      created[id] = route === undefined ? { flow: id } : { flow: id, route }
      if (route !== undefined) wanted.push({ labels: [`aidp:${route}`], keywords: [], service: id, others: {} })
    }
    setRepos((list) => ({ ...list, ...created }))
    setRules((list) => [...list, ...wanted])
    setPending('')
  }

  return (
    <form onSubmit={submit} className="flex min-w-0 flex-col gap-5" aria-label="Routage des issues">
      <div>
        <h3 className="text-sm font-semibold text-ink">Routage des issues vers un flow</h3>
        <p className="text-xs text-ink-faint">Les labels et mots-clés d’une issue décident quel flow la traite.</p>
      </div>
      <label className="flex max-w-xs flex-col gap-1 text-xs text-ink-muted">
        Vitesse de traitement par défaut (track)
        <Select className={SELECT_FIELD} value={track} onChange={(event) => setTrack(event.target.value)} aria-label="Track par défaut">
          <option value={NONE}>aucun</option>
          {TRACKS.map((name) => (
            <option key={name} value={name}>
              {name}
            </option>
          ))}
        </Select>
        <Errors messages={fieldErrors(save.error, 'defaults.track')} />
      </label>
      <fieldset className="flex min-w-0 flex-col gap-1">
        <legend className="mb-1 text-xs text-ink-muted">Cibles : flow, template, route et track de chaque cible</legend>
        {targets.length === 0 ? <p className="text-xs text-ink-faint">Aucune cible : ajoutez les flows connus du daemon.</p> : null}
        {targets.length > 0 ? (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[40rem] text-xs">
              <thead>
                <tr>
                  <th className={TH}>Cible</th>
                  <th className={TH}>Flow</th>
                  <th className={TH}>Template</th>
                  <th className={TH}>Route</th>
                  <th className={TH}>Track</th>
                  <th className={TH} />
                </tr>
              </thead>
              <tbody>
                {Object.entries(repos).map(([name, repo]) => (
                  <tr key={name}>
                    <td className="px-1 py-0.5 text-ink-soft" title={name}>
                      {name}
                    </td>
                    <td className="px-1 py-0.5">
                      <Pick label={`${name} flow`} value={repo.flow} ids={flowIds} empty="flow : aucun" onChange={(value) => setField(name, 'flow', value)} />
                    </td>
                    <td className="px-1 py-0.5">
                      <Pick label={`${name} template`} value={repo.template} ids={templateIds} empty="template : aucun" onChange={(value) => setField(name, 'template', value)} />
                    </td>
                    <td className="px-1 py-0.5">
                      <Pick label={`${name} route`} value={repo.route} ids={ROUTES} empty="route : nom" onChange={(value) => setField(name, 'route', value)} />
                    </td>
                    <td className="px-1 py-0.5">
                      <Pick label={`${name} track`} value={repo.track} ids={TRACKS} empty="track : défaut" onChange={(value) => setField(name, 'track', value)} />
                    </td>
                    <td className="px-1 py-0.5">
                      <Button
                        className={TOUCH}
                        aria-label={`Retirer la cible ${name}`}
                        onClick={() => setRepos((list) => Object.fromEntries(Object.entries(list).filter(([key]) => key !== name)))}
                      >
                        Retirer
                      </Button>
                      <Errors messages={['flow', 'template', 'route', 'track'].flatMap((field) => fieldErrors(save.error, `repos.${name}.${field}`))} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : null}
        <div className="flex flex-wrap items-center gap-2">
          <Button className={TOUCH} disabled={missingFlows.length === 0} onClick={() => addFlows(missingFlows)}>
            Ajouter tous les flows connus{missingFlows.length > 0 ? ` (${missingFlows.length})` : ''}
          </Button>
          <Select className={`${SELECT_FIELD} md:w-auto`} aria-label="Flow à ajouter" value={pending} onChange={(event) => setPending(event.target.value)}>
            <option value={NONE}>Choisir un flow…</option>
            {missingFlows.map((id) => (
              <option key={id} value={id}>
                {id}
              </option>
            ))}
          </Select>
          <Button className={TOUCH} disabled={pending === NONE} onClick={() => addFlows([pending])}>
            Ajouter ce flow
          </Button>
        </div>
      </fieldset>
      <fieldset className="flex min-w-0 flex-col gap-3">
        <legend className="mb-1 text-xs text-ink-muted">Règles (la première qui correspond gagne)</legend>
        {rules.map((rule, index) => (
          <div key={index} className="flex min-w-0 flex-col gap-2 rounded-card border border-line p-3">
            <div className="grid gap-3 md:grid-cols-2">
              <div className="flex flex-col gap-1">
                <span className="text-xs text-ink-muted">Labels de l’issue</span>
                <ChipInput label={`Labels ${index + 1}`} value={rule.labels} suggestions={LABEL_SUGGESTIONS} placeholder="aidp:art, pixel:*" onChange={(labels) => setRule(index, { labels })} />
              </div>
              <div className="flex flex-col gap-1">
                <span className="text-xs text-ink-muted">Mots-clés du titre ou de la description</span>
                <ChipInput label={`Mots-clés ${index + 1}`} value={rule.keywords} placeholder="sprite, tileset" onChange={(keywords) => setRule(index, { keywords })} />
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-xs text-ink-muted">Alors utiliser la cible</span>
              <div className="min-w-40">
                <Pick label={`Service ${index + 1}`} value={rule.service} ids={targets} empty="cible…" onChange={(value) => setRule(index, { service: value })} />
              </div>
              <Button className={TOUCH} aria-label={`Retirer la règle de routage ${index + 1}`} onClick={() => setRules((list) => list.filter((_, at) => at !== index))}>
                Retirer
              </Button>
              {Object.keys(rule.others).length > 0 ? <span className="text-xs text-ink-faint">{describeOthers(rule.others)}</span> : null}
            </div>
            <Errors
              messages={[
                ...fieldErrors(save.error, `rules.${index}.match`),
                ...fieldErrors(save.error, `rules.${index}.match.labels`),
                ...fieldErrors(save.error, `rules.${index}.match.keywords`),
                ...fieldErrors(save.error, `rules.${index}.service`),
                ...fieldErrors(save.error, `rules.${index}.route`),
                ...fieldErrors(save.error, `rules.${index}`),
              ]}
            />
          </div>
        ))}
        <div>
          <Button className={TOUCH} onClick={() => setRules((list) => [...list, { labels: [], keywords: [], service: targets[0] ?? '', others: {} }])}>
            Ajouter une règle
          </Button>
        </div>
        <Errors messages={fieldErrors(save.error, 'rules')} />
      </fieldset>
      <SectionFooter dirty={dirty} pending={save.isPending} error={save.error} saved={save.data} onCancel={cancel} />
    </form>
  )
}
