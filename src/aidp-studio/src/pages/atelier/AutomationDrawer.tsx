import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState, type FormEvent, type ReactNode } from 'react'
import { apiPost, apiPut } from '../../api/http'
import type { Automation } from '../../api/generated/Automation'
import { queryKeys, useProjects } from '../../api/queries'
import type { Project } from '../../api/types'
import { useCurrentProject } from '../../components/ProjectSelector'
import { Button } from '../../components/ui/Button'
import { Dialog } from '../../components/ui/Dialog'
import { Select, TextArea, TextInput } from '../../components/ui/Fields'
import { Icon } from '../../components/ui/Icon'
import { showToast } from '../../lib/toast'
import { useCatalogTemplates } from '../settings/queries'
import { automationBody, blankForm, formOf, type AutomationForm } from './automationForm'

const WHENS = [['every', 'Intervalle'], ['daily', 'Chaque jour'], ['cron', 'Expression cron'], ['event', 'Sur événement']] as const
const ACTIONS = [['prompt', 'Consigne à un agent'], ['launch', 'Lancer un pipeline'], ['command', 'Commande']] as const
const EVENTS = ['flow.ended', 'session.ended', 'github.pull_request']

const Field = ({ label, children }: { label: string; children: ReactNode }) => (
  <label className="flex flex-col gap-1.5">
    <span className="text-xs font-semibold text-ink-muted">{label}</span>
    {children}
  </label>
)

function Chips({ label, choices, selected, onPick }: { label: string; choices: readonly (readonly [string, string])[]; selected: readonly string[]; onPick: (id: string) => void }) {
  return (
    <div role="group" aria-label={label} className="flex flex-col gap-1.5">
      <span className="text-xs font-semibold text-ink-muted">{label}</span>
      <div className="flex flex-wrap gap-1.5">
        {choices.map(([id, text]) => (
          <Button key={id} aria-pressed={selected.includes(id)} onClick={() => onPick(id)}>{text}</Button>
        ))}
      </div>
    </div>
  )
}

type DrawerProps = { automation: Automation | null; onClose: () => void }

/** Creates an automation, or edits `automation`. The form reads the projects once, so it waits for them. */
export function AutomationDrawer(props: DrawerProps) {
  const projects = useProjects()
  return projects.isPending ? null : <AutomationEditor {...props} projects={projects.data ?? []} />
}

function AutomationEditor({ automation, onClose, projects: loaded }: DrawerProps & { projects: Project[] }) {
  const queryClient = useQueryClient()
  const [projects] = useState(() => loaded)
  const current = useCurrentProject()
  const templates = useCatalogTemplates()
  const [form, setForm] = useState<AutomationForm>(() => (automation ? formOf(automation, projects) : blankForm(current ?? '')))
  const set = (patch: Partial<AutomationForm>) => setForm((value) => ({ ...value, ...patch }))
  const templateId = form.templateId || (templates.data?.[0]?.id ?? '')
  const body = automationBody({ ...form, templateId }, automation ?? undefined, projects)
  const save = useMutation({
    retry: false,
    mutationFn: () => (automation ? apiPut(`/automations/${encodeURIComponent(automation.id)}`, body) : apiPost('/automations', body)),
    onSuccess: () => {
      showToast(automation ? `Tâche « ${form.name} » modifiée` : `Tâche « ${form.name} » créée`)
      void queryClient.invalidateQueries({ queryKey: queryKeys.automations })
      onClose()
    },
  })
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (body && !save.isPending) save.mutate()
  }
  const title = automation ? 'Modifier la tâche' : 'Nouvelle tâche'
  const templateIds = (templates.data ?? []).map((template) => template.id)
  return (
    <Dialog label={title} onClose={onClose} placement="right" className="flex h-full w-[440px] max-w-full flex-col border-l border-line-strong bg-panel pt-[env(safe-area-inset-top)] text-sm text-ink">
      <header className="flex items-center justify-between gap-2 border-b border-line px-3.5 py-2.5">
        <h2 className="m-0 text-base font-semibold">{title}</h2>
        <Button variant="icon" aria-label="Fermer" onClick={onClose}>
          <Icon name="x" size={16} />
        </Button>
      </header>
      <form className="flex min-h-0 flex-1 flex-col" onSubmit={submit}>
        <div className="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto p-3.5">
          <Field label="Nom">
            <TextInput value={form.name} placeholder="revue-du-matin" onChange={(event) => set({ name: event.target.value })} />
          </Field>
          <Chips label="Quand" choices={WHENS} selected={[form.when]} onPick={(when) => set({ when: when as AutomationForm['when'] })} />
          {form.when === 'keep' ? <p className="text-xs text-ink-faint">Déclencheur actuel conservé ({automation?.trigger.kind}).</p> : null}
          {form.when === 'every' ? (
            <Field label="Toutes les (minutes)">
              <TextInput type="number" min="1" step="any" value={form.minutes} onChange={(event) => set({ minutes: event.target.value })} />
            </Field>
          ) : null}
          {form.when === 'daily' ? (
            <Field label="Heure">
              <TextInput type="time" value={form.time} onChange={(event) => set({ time: event.target.value })} />
            </Field>
          ) : null}
          {form.when === 'cron' ? (
            <Field label="Expression">
              <TextInput className="font-mono" value={form.expr} placeholder="0 9 * * 1-5" onChange={(event) => set({ expr: event.target.value })} />
            </Field>
          ) : null}
          {form.when === 'event' ? (
            <Chips
              label="Événement"
              choices={[...new Set([...EVENTS, ...form.events])].map((id) => [id, id] as const)}
              selected={form.events}
              onPick={(id) => set({ events: form.events.includes(id) ? form.events.filter((event) => event !== id) : [...form.events, id] })}
            />
          ) : null}
          <Chips label="Action" choices={ACTIONS} selected={[form.action]} onPick={(action) => set({ action: action as AutomationForm['action'] })} />
          {form.action === 'keep' ? <p className="text-xs text-ink-faint">Action actuelle conservée ({automation?.action.kind}).</p> : null}
          {form.action === 'prompt' ? (
            <Field label="Consigne">
              <TextArea rows={4} value={form.prompt} placeholder="Décris le résultat attendu" onChange={(event) => set({ prompt: event.target.value })} />
            </Field>
          ) : null}
          {form.action === 'launch' ? (
            <Field label="Pipeline">
              <Select value={templateId} onChange={(event) => set({ templateId: event.target.value })}>
                {templateId && !templateIds.includes(templateId) ? <option value={templateId}>{templateId}</option> : null}
                {templateIds.map((id) => <option key={id} value={id}>{id}</option>)}
              </Select>
              {templates.isError ? <span role="alert" className="text-xs text-err">Pipelines illisibles.</span> : null}
            </Field>
          ) : null}
          {form.action === 'command' ? (
            <Field label="Programme et arguments (un par ligne)">
              <TextArea rows={3} className="font-mono" value={form.command} placeholder={'python\nscript.py'} onChange={(event) => set({ command: event.target.value })} />
            </Field>
          ) : null}
          {form.action === 'keep' ? null : (
            <Field label="Projet">
              <Select value={form.projectId} onChange={(event) => set({ projectId: event.target.value })}>
                <option value="">Aucun</option>
                {form.projectId && !projects.some((project) => project.id === form.projectId) ? <option value={form.projectId}>{form.projectId}</option> : null}
                {projects.map((project) => <option key={project.id} value={project.id}>{project.name}</option>)}
              </Select>
            </Field>
          )}
          {save.isError ? <p role="alert" className="text-xs text-err">Enregistrement impossible : {save.error.message}</p> : null}
        </div>
        <footer className="flex justify-end gap-2 border-t border-line px-3.5 py-2.5 pb-[max(0.625rem,env(safe-area-inset-bottom))]">
          <Button onClick={onClose}>Annuler</Button>
          <Button variant="primary" type="submit" disabled={!body || save.isPending}>{automation ? 'Enregistrer' : 'Créer la tâche'}</Button>
        </footer>
      </form>
    </Dialog>
  )
}
