import type { FormEvent } from 'react'
import { useState } from 'react'
import { clearToken } from '../../api/auth'
import { IS_ANDROID, IS_DESK } from '../../api/base'
import { fieldErrors } from '../../api/send'
import { PERMISSION_MODES, type GeneralSettings } from '../../api/types/general'
import { Async } from '../../components/Async'
import { BUTTON, SELECT } from '../../components/ui/classes'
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
import { getKey, useGeneralDraft, type GeneralKey } from './generalDraft'
import { BTN, ChipInput } from './providersParts'
import { useGeneral, useSaveGeneral } from './queries'
import { Field, Group, NumberField, SectionFooter, SectionShell, useReportDirty } from './settingsParts'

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
  const save = useSaveGeneral()
  const form = useGeneralDraft(settings, KEYS)
  useReportDirty(form.dirty)
  const field = (key: GeneralKey) => ({
    keyName: key,
    env: settings.env[key],
    restart: settings.restart.includes(key),
    modified: form.isSet(key) && JSON.stringify(form.shown(key)) !== JSON.stringify(getKey(settings.values, key)),
    errors: fieldErrors(save.error, key),
  })
  const locked = (key: GeneralKey) => settings.env[key] !== undefined
  const number = (key: GeneralKey, min: number, max: number, scale = 1) => {
    const raw = form.shown(key)
    const value = typeof raw === 'number' ? Number((raw * scale).toFixed(2)) : min
    return (
      <div className="flex flex-wrap items-center gap-2">
        <NumberField id={key} value={value} min={min} max={max} integer={scale === 1} disabled={locked(key)} onChange={(n) => form.set(key, scale === 1 ? n : n / scale)} />
        {form.isSet(key) && !locked(key) ? (
          <button type="button" className={BTN} onClick={() => form.set(key, null)}>
            Rétablir le défaut
          </button>
        ) : null}
        {typeof form.defaultOf(key) === 'number' ? <span className="text-xs text-ink-faint">{`défaut : ${Number(((form.defaultOf(key) as number) * scale).toFixed(2))}${scale === 1 ? '' : ' %'}`}</span> : null}
      </div>
    )
  }
  const autoClose = form.shown('sessions.auto_close')
  const mode = String(form.shown('sessions.default_permission_mode') ?? 'default')
  const origins = (form.shown('daemon.allowed_origins') as string[] | null) ?? []

  function submit(event: FormEvent) {
    event.preventDefault()
    if (form.patch) save.mutate(form.patch)
  }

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
          <select
            id="sessions.auto_close"
            className={`${SELECT} md:max-w-xs`}
            disabled={locked('sessions.auto_close')}
            value={autoClose === null || autoClose === undefined ? '' : String(autoClose)}
            onChange={(event) => form.set('sessions.auto_close', event.target.value === '' ? null : event.target.value === 'true')}
          >
            {Object.entries(AUTO_CLOSE).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Étapes en parallèle" help="Nombre d’étapes d’un pipeline lancées en même temps quand le pipeline n’en fixe pas (1 à 16)." htmlFor="sessions.max_parallel" {...field('sessions.max_parallel')}>
          {number('sessions.max_parallel', 1, 16)}
        </Field>
        <Field label="Mode de permission des nouvelles conversations" help="Mode proposé au départ dans « Nouvelle conversation »." htmlFor="sessions.default_permission_mode" {...field('sessions.default_permission_mode')}>
          <select
            id="sessions.default_permission_mode"
            className={`${SELECT} md:max-w-xs`}
            disabled={locked('sessions.default_permission_mode')}
            value={mode}
            onChange={(event) => form.set('sessions.default_permission_mode', event.target.value)}
          >
            {PERMISSION_MODES.map((value) => (
              <option key={value} value={value}>
                {modeLabel(value)}
              </option>
            ))}
          </select>
        </Field>
      </Group>
      <SectionFooter dirty={form.dirty} pending={save.isPending} error={save.error} saved={save.data} reload={save.data?.reloadRequired === true} onCancel={form.cancel} />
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
              <button type="button" className={BUTTON} onClick={() => void askPermission()}>
                Autoriser les notifications
              </button>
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

/** « Général »: theme, notifications, connection and the daemon / sessions defaults. */
export function GeneralSection() {
  const query = useGeneral()
  const theme = useTheme()
  return (
    <SectionShell title="Général" description="Apparence, notifications, connexion au daemon, démarrage du daemon et comportement des sessions.">
      <Group title="Apparence">
        <div className="inline-flex overflow-hidden rounded-sm border border-line-strong bg-card" role="group" aria-label="Thème">
          {(['dark', 'light'] as const).map((mode) => (
            <button
              key={mode}
              type="button"
              aria-pressed={theme === mode}
              onClick={() => setTheme(mode)}
              className={`h-7 px-3 text-[13px] font-medium transition-colors first:border-r first:border-line-strong ${
                theme === mode ? 'bg-raised font-semibold text-ink' : 'text-ink-muted hover:text-ink'
              }`}
            >
              {mode === 'dark' ? 'Sombre' : 'Clair'}
            </button>
          ))}
        </div>
      </Group>
      <NotificationsGroup />
      <Group title="Connexion">
        <div>
          <button type="button" className={`${BUTTON} min-h-11 md:min-h-0`} onClick={clearToken}>
            Se déconnecter
          </button>
        </div>
      </Group>
      <Async query={query} what="Réglages généraux">
        {(settings) => <GeneralForm settings={settings} />}
      </Async>
    </SectionShell>
  )
}
