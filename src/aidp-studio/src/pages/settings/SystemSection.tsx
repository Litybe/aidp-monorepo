import { TextInput } from '../../components/ui/Fields'
import { Button } from '../../components/ui/Button'
import { useState, type FormEvent, type ReactNode } from 'react'
import { ApiValidationError } from '../../api/send'
import { Async } from '../../components/Async'
import { FIELD, TOUCH } from './providersParts'
import { useSaveSystem, useSystem } from './queries'
import { Field, Group, NumberField, SectionFooter, SectionShell, useReportDirty } from './settingsParts'
import {
  FIELD_DOCS,
  REINDEX_KEYS,
  SECTION_TITLES,
  belowMin,
  fieldIssues,
  fieldKind,
  fieldRange,
  humanize,
  isReadOnly,
  isRestart,
  join,
  mergeRefresh,
  putBody,
  rangeText,
  sameValue,
  setAt,
  touchedPaths,
  unknownLine,
  valueAt,
  widgetKind,
  type Json,
  type SystemSettings,
} from './systemDraft'

type Obj = Record<string, Json>

const shown = (v: Json): string => (typeof v === 'string' ? v : JSON.stringify(v))

function SystemForm({ data }: { data: SystemSettings }) {
  const save = useSaveSystem()
  const [draft, setDraft] = useState<Obj>(data.system)
  const [seen, setSeen] = useState(data)
  const [reload, setReload] = useState(false)
  // A refetch updates the untouched fields and keeps the ones being edited.
  if (seen !== data) {
    setSeen(data)
    setDraft(mergeRefresh(draft, touchedPaths(seen.system, draft), data.system) as Obj)
  }
  const body = putBody(data.system, draft)
  const dirty = body !== null
  useReportDirty(dirty)
  const defaults = data.defaults ?? {}
  const limits = data.limits
  const issues = fieldIssues(save.error instanceof ApiValidationError ? save.error.general : [])
  const errorsAt = (path: string): string[] => {
    const own = save.error instanceof ApiValidationError ? (save.error.byPath().get(`system.${path}`) ?? save.error.byPath().get(path) ?? []) : []
    const line = issues.get(path) ?? issues.get(`system.${path}`)
    return line === undefined ? own : [...own, line]
  }
  const edit = (path: string, value: Json) => setDraft((current) => setAt(current, path, value))

  function submit(event: FormEvent) {
    event.preventDefault()
    if (body === null) return
    save.mutate(body, {
      onSuccess: (reply) => {
        setDraft(reply.system)
        setReload((current) => current || reply.reloadRequired)
      },
    })
  }

  function leaf(path: string, key: string, current: Json) {
    const readOnly = isReadOnly(path)
    const kind = fieldKind(path, current, defaults, limits)
    const modified = !readOnly && !sameValue(valueAt(data.system, path), current)
    const fallback = valueAt(defaults, path)
    const offDefault = !readOnly && fallback !== undefined && widgetKind(fallback) !== 'group' && !sameValue(fallback, current)
    const [lo, hi] = fieldRange(limits, path)
    const low = belowMin(limits, path, valueAt(data.stored, path))
    const range = rangeText(limits, path)
    const hints = [
      readOnly ? 'modifiable uniquement dans config.yaml' : null,
      REINDEX_KEYS.includes(path) ? 's’applique aux fichiers indexés ensuite' : null,
      range && !readOnly ? range : null,
      low !== undefined && !readOnly ? `inférieur au minimum (${low})` : null,
    ].filter((hint): hint is string => hint !== null)
    return (
      <Field key={path} label={humanize(key)} keyName={path} help={FIELD_DOCS[path]} restart={isRestart(path)} modified={modified} errors={errorsAt(path)} htmlFor={path}>
        <div className="flex flex-wrap items-center gap-2">
          {readOnly || kind === 'unsupported' ? (
            <code className="break-all text-xs text-ink">{shown(current)}</code>
          ) : kind === 'text' ? (
            <TextInput id={path} className={`${FIELD} md:max-w-md`} value={String(current)} onChange={(event) => edit(path, event.target.value)} />
          ) : (
            <NumberField id={path} value={Number(current)} min={lo} {...(hi < Number.MAX_VALUE ? { max: hi } : {})} integer={kind === 'integer'} onChange={(n) => edit(path, n)} />
          )}
          {offDefault ? (
            <>
              <span className="text-xs text-ink-faint">{`défaut : ${shown(fallback)}`}</span>
              <Button className={TOUCH} onClick={() => edit(path, fallback)}>
                Rétablir le défaut
              </Button>
            </>
          ) : null}
        </div>
        {hints.length > 0 ? <p className="text-xs text-accent">{hints.join(' · ')}</p> : null}
      </Field>
    )
  }

  function fields(prefix: string, value: Json): ReactNode {
    if (widgetKind(value) !== 'group') return null
    return Object.entries(value as Obj).map(([key, child]) => {
      const path = join(prefix, key)
      if (widgetKind(child) !== 'group') return leaf(path, key, child)
      return (
        <div key={path} className="flex flex-col gap-3 border-l border-line pl-3">
          <div>
            <code className="text-xs text-ink">{key}</code>
            {FIELD_DOCS[path] ? <p className="text-xs text-ink-faint">{FIELD_DOCS[path]}</p> : null}
          </div>
          {fields(path, child)}
        </div>
      )
    })
  }

  const unknown = unknownLine(data.unknown)
  return (
    <form onSubmit={submit} className="flex flex-col gap-4" aria-label="Réglages système">
      {unknown ? <p className="text-xs text-accent">{unknown}</p> : null}
      {SECTION_TITLES.filter(([name]) => draft[name] !== undefined).map(([name, title]) => (
        <Group key={name} title={title}>
          {fields(name, draft[name])}
        </Group>
      ))}
      <SectionFooter dirty={dirty} pending={save.isPending} error={save.error} saved={save.data} reload={reload} onCancel={() => setDraft(data.system)} />
    </form>
  )
}

/** « Système »: the tuning keys of the daemon's `config.yaml`, as the Desk « Réglages système » card. */
export function SystemSection() {
  const query = useSystem()
  return (
    <SectionShell title="Système" description="Réglages fins du daemon (délais, limites, mémoire, caches). Les valeurs par défaut conviennent à la plupart des usages.">
      <Async query={query} what="Réglages système">
        {(data) => <SystemForm data={data} />}
      </Async>
    </SectionShell>
  )
}
