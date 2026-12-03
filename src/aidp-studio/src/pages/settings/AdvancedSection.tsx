import { useState, type FormEvent } from 'react'
import { Async } from '../../components/Async'
import type { RoutingSettings } from '../../api/types/settings'
import { INPUT } from '../../components/ui/classes'
import { useCatalogFlows, useCatalogTemplates, useRouting, useSaveRouting, useSlots } from './queries'
import { Group, SectionFooter, SectionShell, useReportDirty } from './settingsParts'

/** The raw `routing.yaml` as JSON: for what the forms of « Routage » do not show. */
function RoutingJson({ settings }: { settings: RoutingSettings }) {
  const save = useSaveRouting()
  const stored = JSON.stringify(settings, null, 2)
  const [text, setText] = useState(stored)
  const [seen, setSeen] = useState(stored)
  if (seen !== stored) {
    if (text === seen) setText(stored)
    setSeen(stored)
  }
  const dirty = text !== stored
  useReportDirty(dirty)
  let parsed: RoutingSettings | null = null
  let problem = ''
  try {
    parsed = JSON.parse(text) as RoutingSettings
  } catch (error) {
    problem = `JSON invalide : ${error instanceof Error ? error.message : String(error)}`
  }
  function submit(event: FormEvent) {
    event.preventDefault()
    if (parsed) save.mutate(parsed)
  }
  return (
    <form onSubmit={submit} className="flex flex-col gap-2" aria-label="Routage JSON">
      <textarea className={`${INPUT} h-64 w-full font-mono text-xs`} aria-label="Routage JSON" spellCheck={false} value={text} onChange={(event) => setText(event.target.value)} />
      {problem !== '' ? (
        <span role="alert" className="text-xs text-rose-400">
          {problem}
        </span>
      ) : null}
      <SectionFooter dirty={dirty} pending={save.isPending} error={save.error} saved={save.data} blocked={parsed === null} onCancel={() => setText(stored)} />
    </form>
  )
}

/** « Avancé »: dispatcher slots, catalogs and the raw routing file. */
export function AdvancedSection() {
  const routing = useRouting()
  const slots = useSlots()
  const flows = useCatalogFlows()
  const templates = useCatalogTemplates()
  return (
    <SectionShell title="Avancé" description="Informations du dispatcher, catalogues connus et édition directe du routage.">
      <Group title="Slots du dispatcher" hint="Nombre de runs lancés en même temps (lecture seule).">
        <Async query={slots} what="Slots">
          {(value) => <p className="text-sm">{value ? `${value.used} utilisés sur ${value.max}` : 'non communiqués par le daemon'}</p>}
        </Async>
      </Group>
      <section aria-label="Catalogues">
        <Group title="Catalogues" hint="Flows et templates connus du daemon (lecture seule).">
          <div className="grid gap-4 md:grid-cols-2">
            <div>
              <h4 className="mb-1 text-xs text-ink-muted">Flows</h4>
              <Async query={flows} what="Catalogue des flows">
                {(items) => (
                  <ul className="flex flex-col gap-0.5 text-xs">
                    {items.map((flow) => (
                      <li key={flow.id} title={flow.description}>
                        {flow.name ?? flow.id}
                      </li>
                    ))}
                  </ul>
                )}
              </Async>
            </div>
            <div>
              <h4 className="mb-1 text-xs text-ink-muted">Templates</h4>
              <Async query={templates} what="Catalogue des templates">
                {(items) => (
                  <ul className="flex flex-col gap-0.5 text-xs">
                    {items.map((template) => (
                      <li key={template.id}>
                        {template.id}
                        {template.stageCount !== undefined ? <span className="text-ink-faint"> · {template.stageCount} stages</span> : null}
                      </li>
                    ))}
                  </ul>
                )}
              </Async>
            </div>
          </div>
        </Group>
      </section>
      <Group title="Routage : édition JSON brute" hint="Remplace le routage des issues tel quel. Le formulaire de la section Routage est plus sûr.">
        <Async query={routing} what="Routage">
          {(settings) => <RoutingJson settings={settings} />}
        </Async>
      </Group>
    </SectionShell>
  )
}
