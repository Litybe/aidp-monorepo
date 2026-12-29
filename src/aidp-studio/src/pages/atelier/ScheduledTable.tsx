import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState, type ReactNode } from 'react'
import { apiSend } from '../../api/http'
import { HERMES_CRON_KEY, useAutomationRuns } from '../../api/f1queries'
import type { Automation } from '../../api/generated/Automation'
import type { HermesCronJob } from '../../api/generated/HermesCronJob'
import { queryKeys } from '../../api/queries'
import { Button } from '../../components/ui/Button'
import { Icon } from '../../components/ui/Icon'
import { Menu, MenuItem } from '../../components/ui/Menu'
import { Switch } from '../../components/ui/Switch'
import { formatDateTime } from '../../lib/format'
import { showToast } from '../../lib/toast'
import { scheduleLabel, triggerLabel, triggerRaw } from './automationForm'
import { DETAIL, HEAD, OPENER, ROW, TABLE, TAG } from './table'

const COLUMNS = 'lg:grid-cols-[minmax(10rem,1.6fr)_4.5rem_repeat(3,minmax(6.5rem,1fr))_2.75rem_2rem]'
const FAILED = ['failed', 'error']

interface LineProps {
  name: string
  engine: 'AIDP' | 'Hermes'
  trigger: string
  raw: string
  lastRunAt: string | null | undefined
  lastStatus: string | null | undefined
  next: string
  enabled: boolean
  switchLabel: string
  busy: boolean
  open: boolean
  onOpen: () => void
  onToggle: (enabled: boolean) => void
  actions?: ReactNode
  detail: ReactNode
}

function Line({ name, engine, trigger, raw, lastRunAt, lastStatus, next, enabled, switchLabel, busy, open, onOpen, onToggle, actions, detail }: LineProps) {
  const failed = FAILED.includes(lastStatus ?? '')
  return (
    <div>
      <div className={`${ROW} ${COLUMNS} hover:bg-card`}>
        <Button variant="bare" className={OPENER} aria-expanded={open} title={name} onClick={onOpen}>{name}</Button>
        <span><span className={TAG}>{engine}</span></span>
        <span title={raw}>{trigger}</span>
        <span className={`flex items-center gap-1.5 ${failed ? 'text-err' : lastRunAt ? '' : 'text-ink-faint'}`} title={lastStatus ?? undefined}>
          <span className="text-ink-faint lg:hidden">Dernier :</span>
          {lastRunAt ? <span aria-hidden="true" className={`size-1.5 shrink-0 ${failed ? 'bg-err' : 'rounded-full bg-accent'}`} /> : null}
          {lastRunAt ? formatDateTime(lastRunAt) : 'jamais'}
          {failed ? <span className="sr-only">échec</span> : null}
        </span>
        <span className="text-ink-muted">
          <span className="text-ink-faint lg:hidden">Prochain : </span>
          {enabled ? next : 'en pause'}
        </span>
        <span className="relative z-10 ml-auto lg:ml-0">
          <Switch checked={enabled} label={switchLabel} disabled={busy} onChange={onToggle} />
        </span>
        <span className="relative z-10">{actions}</span>
      </div>
      {open ? <div className={DETAIL}>{detail}</div> : null}
    </div>
  )
}

function Runs({ automation }: { automation: Automation }) {
  const runs = useAutomationRuns(automation.id)
  if (runs.isError) return <p role="alert" className="text-err">Passages illisibles : {runs.error.message}</p>
  if (!runs.data) return <p className="text-ink-faint">Chargement des passages…</p>
  return (
    <>
      {runs.data.length === 0 ? <p className="text-ink-faint">Aucun passage.</p> : null}
      <ul className="max-h-48 overflow-auto">
        {runs.data.map((run) => (
          <li key={run.id} className={FAILED.includes(run.status) ? 'text-err' : ''}>
            {[formatDateTime(run.startedAt), run.status, run.error ?? run.note].filter(Boolean).join(' · ')}
          </li>
        ))}
      </ul>
      <p className="text-ink-faint">{automation.runCount} passages au total</p>
    </>
  )
}

/** AIDP automations (run, edit, delete) then the Hermes cron jobs, which can only be paused and resumed. */
export function ScheduledTable({ automations, jobs, onEdit }: { automations: readonly Automation[]; jobs: readonly HermesCronJob[]; onEdit: (automation: Automation) => void }) {
  const queryClient = useQueryClient()
  const [open, setOpen] = useState<string | null>(null)
  const [menu, setMenu] = useState<{ automation: Automation; anchor: Element } | null>(null)
  const act = useMutation({
    retry: false,
    mutationFn: ({ method, path, body }: { method: 'PUT' | 'POST' | 'DELETE'; path: string; body?: unknown; done?: string }) => apiSend(method, path, body),
    onSuccess: (_, { done }) => done && showToast(done),
    onError: (error) => showToast(`Action impossible : ${error.message}`),
    onSettled: () => Promise.all([queryClient.invalidateQueries({ queryKey: queryKeys.automations }), queryClient.invalidateQueries({ queryKey: HERMES_CRON_KEY })]),
  })
  const path = (automation: Automation) => `/automations/${encodeURIComponent(automation.id)}`
  const toggle = (key: string) => setOpen(open === key ? null : key)
  return (
    <div className={TABLE}>
      <div className={`${HEAD} ${COLUMNS}`}>
        <span>Tâche</span>
        <span>Moteur</span>
        <span>Déclencheur</span>
        <span>Dernier passage</span>
        <span>Prochain</span>
      </div>
      {jobs.map((job) => (
        <Line
          key={`h:${job.id}`}
          name={job.name}
          engine="Hermes"
          trigger={scheduleLabel(job.schedule)}
          raw={job.schedule}
          lastRunAt={job.lastRunAt}
          lastStatus={job.lastStatus}
          next={job.nextRunAt ? formatDateTime(job.nextRunAt) : '—'}
          enabled={job.enabled}
          switchLabel={`${job.enabled ? 'Mettre en pause' : 'Reprendre'} ${job.name}`}
          busy={act.isPending}
          open={open === `h:${job.id}`}
          onOpen={() => toggle(`h:${job.id}`)}
          onToggle={(enabled) => act.mutate({ method: 'PUT', path: `/hermes/cron/${encodeURIComponent(job.id)}`, body: { enabled } })}
          detail={
            <>
              <p className="font-mono">{job.schedule}</p>
              <p className="text-ink-faint">Cron Hermes : lecture et pause seulement ; seul le dernier passage est connu.</p>
            </>
          }
        />
      ))}
      {automations.map((automation) => (
        <Line
          key={automation.id}
          name={automation.name}
          engine="AIDP"
          trigger={triggerLabel(automation.trigger)}
          raw={triggerRaw(automation.trigger)}
          lastRunAt={automation.lastRunAt}
          lastStatus={automation.lastStatus}
          next={automation.nextRunAt ? formatDateTime(automation.nextRunAt) : automation.trigger.kind === 'event' || automation.trigger.kind === 'webhook' ? 'au prochain événement' : '—'}
          enabled={automation.enabled}
          switchLabel={`${automation.enabled ? 'Désactiver' : 'Activer'} ${automation.name}`}
          busy={act.isPending}
          open={open === automation.id}
          onOpen={() => toggle(automation.id)}
          onToggle={(enabled) => act.mutate({ method: 'PUT', path: path(automation), body: { enabled } })}
          actions={
            <Button variant="icon" aria-label={`Actions pour ${automation.name}`} aria-haspopup="menu" onClick={(event) => setMenu({ automation, anchor: event.currentTarget })}>
              <Icon name="dots" size={16} />
            </Button>
          }
          detail={
            <>
              <p className="font-mono">{triggerRaw(automation.trigger)}</p>
              <Runs automation={automation} />
            </>
          }
        />
      ))}
      {menu ? (
        <Menu label={`Actions pour ${menu.automation.name}`} anchor={menu.anchor} onClose={() => setMenu(null)}>
          <MenuItem onClick={() => act.mutate({ method: 'POST', path: `${path(menu.automation)}/run`, body: {}, done: `« ${menu.automation.name} » lancée` })}>Lancer maintenant</MenuItem>
          <MenuItem onClick={() => onEdit(menu.automation)}>Modifier</MenuItem>
          <MenuItem onClick={() => setOpen(menu.automation.id)}>Voir les passages</MenuItem>
          <MenuItem
            danger
            onClick={() => {
              if (window.confirm(`Supprimer « ${menu.automation.name} » définitivement ?`)) act.mutate({ method: 'DELETE', path: path(menu.automation), done: `« ${menu.automation.name} » supprimée` })
            }}
          >
            Supprimer
          </MenuItem>
        </Menu>
      ) : null}
    </div>
  )
}
