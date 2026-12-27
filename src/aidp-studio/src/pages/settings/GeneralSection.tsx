import { Button } from '../../components/ui/Button'
import { Select } from '../../components/ui/Fields'
import { useState } from 'react'
import { clearToken } from '../../api/auth'
import { IS_ANDROID, IS_DESK } from '../../api/base'
import { PERMISSION_MODES, type GeneralSettings } from '../../api/types/general'
import { setExternalSource, useUiPrefs } from '../../api/uiPrefs'
import { Async } from '../../components/Async'
import {
  getWebNotificationPermission,
  NOTIFICATION_LABELS,
  requestWebNotificationPermission,
  setNotificationPref,
  useNotificationPrefs,
  type NotificationKind,
} from '../../lib/notifications'
import { setTheme, useTheme } from '../../lib/theme'
import { MODE_LABELS, type PermissionMode } from '../sessions/chatCapabilities'
import type { GeneralKey } from './generalDraft'
import { ChipInput, TOUCH } from './providersParts'
import { useGeneral } from './queries'
import { Field, Group, NumberField, SectionFooter, SectionShell } from './settingsParts'
import { useGeneralForm } from './useGeneralForm'
import { Marker } from '../../components/ui/Marker'

const KEYS: readonly GeneralKey[] = [
  'daemon.allowed_origins',
  'daemon.max_chain_depth',
  'daemon.automation_max_utilization',
  'sessions.auto_close',
  'sessions.max_parallel',
  'sessions.default_permission_mode',
]

/** The stored mode names of the daemon against the ones of the chat. */
export const modeLabel = (mode: string): string => MODE_LABELS[(mode === 'bypassPermissions' ? 'bypass' : mode) as PermissionMode] ?? mode

const AUTO_CLOSE = { '': 'Règle par défaut', true: 'Toujours', false: 'Jamais' } as const

export function GeneralForm({ settings }: { settings: GeneralSettings }) {
  const { form, field, locked, submit, footer } = useGeneralForm(settings, KEYS)
  const number = (key: GeneralKey, min: number, max: number, scale = 1) => {
    const raw = form.shown(key)
    const value = typeof raw === 'number' ? Number((raw * scale).toFixed(2)) : min
    return (
      <div className="flex flex-wrap items-center gap-2">
        <NumberField id={key} value={value} min={min} max={max} integer={scale === 1} disabled={locked(key)} onChange={(n) => form.set(key, scale === 1 ? n : n / scale)} />
        {form.isSet(key) && !locked(key) ? (
          <Button className={TOUCH} onClick={() => form.set(key, null)}>
            Rétablir le défaut
          </Button>
        ) : null}
        {typeof form.defaultOf(key) === 'number' ? <span className="text-xs text-ink-faint">{`défaut : ${Number(((form.defaultOf(key) as number) * scale).toFixed(2))}${scale === 1 ? '' : ' %'}`}</span> : null}
      </div>
    )
  }
  const autoClose = form.shown('sessions.auto_close')
  const mode = String(form.shown('sessions.default_permission_mode') ?? 'default')
  const origins = (form.shown('daemon.allowed_origins') as string[] | null) ?? []

  return (
    <form onSubmit={submit} className="flex flex-col gap-4" aria-label="Réglages généraux">
      <Group title="Démarrage du daemon" hint="Lus au lancement du daemon ou à chaque usage selon le réglage.">
        <Field label="Origines web autorisées" help="Adresses des applications (web, mobile) autorisées à appeler le daemon, par exemple http://tauri.localhost." {...field('daemon.allowed_origins')}>
          <ChipInput label="Origines autorisées" value={origins} disabled={locked('daemon.allowed_origins')} placeholder="https://…" onChange={(list) => form.set('daemon.allowed_origins', list.length > 0 ? list : null)} />
        </Field>
        <Field label="Profondeur maximale des chaînes de flows" help="Nombre de flows qui peuvent s’enchaîner automatiquement (1 à 10)." htmlFor="daemon.max_chain_depth" {...field('daemon.max_chain_depth')}>
          {number('daemon.max_chain_depth', 1, 10)}
        </Field>
        <Field label="Plafond d’utilisation de l’abonnement par l’automatisation" help="Au-delà de ce pourcentage d’usage, l’automatisation se met en pause (10 à 100 %)." htmlFor="daemon.automation_max_utilization" {...field('daemon.automation_max_utilization')}>
          {number('daemon.automation_max_utilization', 10, 100, 100)}
        </Field>
      </Group>
      <Group title="Sessions">
        <Field label="Fermeture automatique des sessions" help="Règle par défaut : les sessions ouvertes depuis l’interface restent ouvertes, les autres se ferment à la fin." htmlFor="sessions.auto_close" {...field('sessions.auto_close')}>
          <Select
            id="sessions.auto_close"
            className="md:max-w-xs"
            disabled={locked('sessions.auto_close')}
            value={autoClose === null || autoClose === undefined ? '' : String(autoClose)}
            onChange={(event) => form.set('sessions.auto_close', event.target.value === '' ? null : event.target.value === 'true')}
          >
            {Object.entries(AUTO_CLOSE).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </Select>
        </Field>
        <Field label="Étapes en parallèle" help="Nombre d’étapes d’un pipeline lancées en même temps quand le pipeline n’en fixe pas (1 à 16)." htmlFor="sessions.max_parallel" {...field('sessions.max_parallel')}>
          {number('sessions.max_parallel', 1, 16)}
        </Field>
        <Field label="Mode de permission des nouvelles conversations" help="Mode proposé au départ dans « Nouvelle conversation »." htmlFor="sessions.default_permission_mode" {...field('sessions.default_permission_mode')}>
          <Select
            id="sessions.default_permission_mode"
            className="md:max-w-xs"
            disabled={locked('sessions.default_permission_mode')}
            value={mode}
            onChange={(event) => form.set('sessions.default_permission_mode', event.target.value)}
          >
            {PERMISSION_MODES.map((value) => (
              <option key={value} value={value}>
                {modeLabel(value)}
              </option>
            ))}
          </Select>
        </Field>
      </Group>
      <SectionFooter {...footer} />
    </form>
  )
}

const NOTIFICATION_KINDS: readonly NotificationKind[] = ['permission', 'ci', 'quota']

function NotificationsGroup() {
  const prefs = useNotificationPrefs()
  const [webPerm, setWebPerm] = useState(getWebNotificationPermission)
  const showWebBanner = !IS_DESK && !IS_ANDROID && webPerm !== 'unsupported'

  async function askPermission() {
    setWebPerm(await requestWebNotificationPermission())
  }

  return (
    <Group title="Notifications" hint="Alertes locales émises à partir du flux SSE du daemon.">
      {showWebBanner ? (
        <div className="flex flex-wrap items-center gap-3 text-xs text-ink-muted">
          {webPerm === 'granted' ? (
            <span>Notifications navigateur autorisées.</span>
          ) : webPerm === 'denied' ? (
            <span>Notifications bloquées par le navigateur (à réautoriser dans les réglages du site).</span>
          ) : (
            <>
              <span>Autorisation navigateur requise pour recevoir les alertes web.</span>
              <Button onClick={() => void askPermission()}>
                Autoriser les notifications
              </Button>
            </>
          )}
        </div>
      ) : null}
      <div className="flex flex-col gap-2">
        {NOTIFICATION_KINDS.map((kind) => {
          const { label, help } = NOTIFICATION_LABELS[kind]
          return (
            <label key={kind} className="flex min-h-11 cursor-pointer items-start gap-2.5 text-sm text-ink md:min-h-0">
              <input
                type="checkbox"
                className="mt-1 accent-accent"
                checked={prefs[kind]}
                onChange={(event) => setNotificationPref(kind, event.target.checked)}
              />
              <span className="flex flex-col">
                <span className="font-medium">{label}</span>
                <span className="text-xs text-ink-faint">{help}</span>
              </span>
            </label>
          )
        })}
      </div>
    </Group>
  )
}

/** Provider ids that can list the sessions started outside AIDP. */
const EXTERNAL_SOURCES = [['claude', 'Claude'], ['agy', 'Antigravity']] as const

function SessionSourcesGroup() {
  const { externalSources } = useUiPrefs()
  return (
    <Group title="Sources de la liste des sessions" hint="Les conversations lancées depuis AIDP sont toujours affichées. Cochez un outil pour lister aussi les sessions ouvertes en dehors d’AIDP ; la page Recherche les trouve dans tous les cas.">
      <div className="flex flex-col gap-2">
        {EXTERNAL_SOURCES.map(([id, label]) => (
          <label key={id} className="flex min-h-11 cursor-pointer items-center gap-2.5 text-sm font-medium text-ink md:min-h-0">
            <input type="checkbox" className="accent-accent" checked={externalSources.includes(id)} onChange={(event) => setExternalSource(id, event.target.checked)} />
            {label}
          </label>
        ))}
      </div>
    </Group>
  )
}

/** « Général »: theme, notifications, connection and the daemon / sessions defaults. */
export function GeneralSection() {
  const query = useGeneral()
  const theme = useTheme()
  return (
    <SectionShell title="Général" description="Apparence, notifications, connexion au daemon, démarrage du daemon et comportement des sessions.">
      <Group title="Apparence">
        <div className="inline-flex overflow-hidden rounded-sm border border-line-strong bg-card" role="group" aria-label="Thème">
          {(['dark', 'light'] as const).map((mode) => (
            <Button
              variant="bare"
              key={mode}
              aria-pressed={theme === mode}
              onClick={() => setTheme(mode)}
              className={`relative isolate h-7 px-3 text-[13px] font-medium transition-colors first:border-r first:border-line-strong ${
                theme === mode ? 'font-semibold text-ink' : 'text-ink-muted hover:text-ink'
              }`}
            >
              {theme === mode ? <Marker group="theme" className="absolute inset-0 -z-10 bg-raised" /> : null}
              {mode === 'dark' ? 'Sombre' : 'Clair'}
            </Button>
          ))}
        </div>
      </Group>
      <SessionSourcesGroup />
      <NotificationsGroup />
      <Group title="Connexion">
        <div>
          <Button className="min-h-11 md:min-h-0" onClick={clearToken}>
            Se déconnecter
          </Button>
        </div>
      </Group>
      <Async query={query} what="Réglages généraux">
        {(settings) => <GeneralForm settings={settings} />}
      </Async>
    </SectionShell>
  )
}
