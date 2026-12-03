import { useNavigate, useSearch } from '@tanstack/react-router'
import { useCallback, useState, type ComponentType } from 'react'
import { PageHeader } from '../../components/ui/PageHeader'
import { SELECT } from '../../components/ui/classes'
import { AdvancedSection } from './AdvancedSection'
import { GeneralSection } from './GeneralSection'
import { ModelsSection } from './ModelsSection'
import { ProjectsSection } from './ProjectsSection'
import { ProvidersPanel } from './ProvidersCard'
import { RoutingSection } from './RoutingSection'
import { DirtyContext } from './settingsParts'
import { SystemSection } from './SystemSection'

interface SectionDef {
  id: string
  label: string
  Component: ComponentType
}

export const SECTIONS: readonly SectionDef[] = [
  { id: 'general', label: 'Général', Component: GeneralSection },
  { id: 'projets', label: 'Projets', Component: ProjectsSection },
  { id: 'fournisseurs', label: 'Fournisseurs', Component: ProvidersPanel },
  { id: 'routage', label: 'Routage', Component: RoutingSection },
  { id: 'modeles', label: 'Modèles', Component: ModelsSection },
  { id: 'systeme', label: 'Système', Component: SystemSection },
  { id: 'avance', label: 'Avancé', Component: AdvancedSection },
]

const LEAVE = 'Des modifications ne sont pas enregistrées dans cette section. Les abandonner ?'

/** Réglages: one section at a time, chosen in the URL (`?section=`), so reload and back keep it. */
export default function SettingsPage() {
  const search = useSearch({ strict: false }) as { section?: unknown }
  const navigate = useNavigate()
  const [dirtyIds, setDirtyIds] = useState<ReadonlySet<string>>(new Set())
  const report = useCallback((id: string, dirty: boolean) => {
    setDirtyIds((current) => {
      if (current.has(id) === dirty) return current
      const next = new Set(current)
      if (dirty) next.add(id)
      else next.delete(id)
      return next
    })
  }, [])
  const current = SECTIONS.find((section) => section.id === search.section) ?? SECTIONS[0]!

  function select(id: string) {
    if (id === current.id) return
    if (dirtyIds.size > 0 && !window.confirm(LEAVE)) return
    void navigate({ to: '.', search: ((previous: Record<string, unknown>) => ({ ...previous, section: id })) as never, replace: false })
  }

  return (
    <section className="flex max-w-5xl flex-col gap-4">
      <PageHeader title="Réglages" subtitle="Configurer AIDP sans toucher au code." />
      <div className="flex flex-col gap-4 md:flex-row md:items-start md:gap-6">
        <label className="md:hidden">
          <span className="sr-only">Section des réglages</span>
          <select className={`${SELECT} min-h-11 w-full`} value={current.id} onChange={(event) => select(event.target.value)}>
            {SECTIONS.map((section) => (
              <option key={section.id} value={section.id}>
                {section.label}
              </option>
            ))}
          </select>
        </label>
        <nav aria-label="Sections des réglages" className="hidden w-44 shrink-0 flex-col gap-0.5 md:sticky md:top-4 md:flex">
          {SECTIONS.map((section) => (
            <button
              key={section.id}
              type="button"
              aria-current={section.id === current.id ? 'page' : undefined}
              onClick={() => select(section.id)}
              className={`rounded-md px-3 py-2 text-left text-sm ${section.id === current.id ? 'bg-accent-soft font-medium text-accent' : 'text-ink-muted hover:bg-raised hover:text-ink'}`}
            >
              {section.label}
            </button>
          ))}
        </nav>
        <div className="min-w-0 flex-1">
          <DirtyContext.Provider value={report}>
            <current.Component key={current.id} />
          </DirtyContext.Provider>
        </div>
      </div>
    </section>
  )
}
