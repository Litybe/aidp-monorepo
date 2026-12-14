import { useSyncExternalStore } from 'react'
import { IS_ANDROID, IS_DESK } from '../api/base'
import type { BusEvent } from '../api/types'
import { sendDeskNotification } from '../desk/native'

export type NotificationKind = 'permission' | 'ci' | 'quota'
export type NotificationPrefs = Record<NotificationKind, boolean>

export const NOTIFICATION_LABELS: Record<NotificationKind, { label: string; help: string }> = {
  permission: { label: 'Permission en attente', help: 'Session en attente d’autorisation ou de réponse, gate de flow.' },
  ci: { label: 'CI terminée', help: 'Checks et workflows GitHub terminés.' },
  quota: { label: 'Quota critique', help: 'Utilisation ≥ 85 % ou dispatcher en pause budget.' },
}

export const DEFAULT_NOTIFICATION_PREFS: NotificationPrefs = {
  permission: true,
  ci: true,
  quota: true,
}

const STORAGE_KEY = 'aidp-studio.notifications'
const CRITICAL_THRESHOLD = 0.85
const DEDUP_TTL_MS = 60_000
const RECONNECT_GRACE_MS = 2_000
const CI_EVENTS = new Set(['github.check_suite', 'github.check_run', 'github.workflow_run', 'github.status'])
const listeners = new Set<() => void>()
const recentKeys = new Map<string, number>()
let cachedPrefs: NotificationPrefs | null = null
let quotaCriticalActive = false
let suppressUntilMs = 0

function readStored(): NotificationPrefs {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) return { ...DEFAULT_NOTIFICATION_PREFS }
    const parsed = JSON.parse(raw) as Partial<Record<NotificationKind, unknown>>
    return {
      permission: typeof parsed.permission === 'boolean' ? parsed.permission : true,
      ci: typeof parsed.ci === 'boolean' ? parsed.ci : true,
      quota: typeof parsed.quota === 'boolean' ? parsed.quota : true,
    }
  } catch {
    return { ...DEFAULT_NOTIFICATION_PREFS }
  }
}

export function getNotificationPrefs(): NotificationPrefs {
  cachedPrefs ??= readStored()
  return cachedPrefs
}

export function setNotificationPref(kind: NotificationKind, enabled: boolean): void {
  const next: NotificationPrefs = { ...getNotificationPrefs(), [kind]: enabled }
  cachedPrefs = next
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next))
  } catch {
    // Storage disabled: keep in memory for this page.
  }
  for (const listener of listeners) listener()
}

export function useNotificationPrefs(): NotificationPrefs {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    getNotificationPrefs,
    () => DEFAULT_NOTIFICATION_PREFS,
  )
}

export function getWebNotificationPermission(): NotificationPermission | 'unsupported' {
  if (typeof Notification === 'undefined') return 'unsupported'
  return Notification.permission
}

export async function requestWebNotificationPermission(): Promise<NotificationPermission | 'unsupported'> {
  if (typeof Notification === 'undefined') return 'unsupported'
  return Notification.requestPermission()
}

export interface NotificationPayload {
  kind: NotificationKind
  title: string
  body: string
  /** True when the event represents a quota critical state (used for edge-triggering). */
  critical?: boolean
}

function obj(data: unknown): Record<string, unknown> | null {
  return typeof data === 'object' && data !== null ? (data as Record<string, unknown>) : null
}

function str(record: Record<string, unknown> | null, key: string): string | null {
  const value = record?.[key]
  return typeof value === 'string' && value.trim().length > 0 ? value.trim() : null
}

function num(record: Record<string, unknown> | null, key: string): number | null {
  const value = record?.[key]
  return typeof value === 'number' && Number.isFinite(value) ? value : null
}

/** Maps an SSE bus event to a user notification, or null when the event should not notify. */
export function notificationForEvent(event: BusEvent): NotificationPayload | null {
  const d = obj(event.data)
  if (event.type === 'session.question') {
    const who = str(d, 'projectName') ?? str(d, 'title') ?? str(d, 'sessionId') ?? 'Session'
    const q = Array.isArray(d?.['questions']) && typeof d['questions'][0] === 'string' ? d['questions'][0] : null
    return { kind: 'permission', title: 'Permission en attente', body: q ? `${who} : ${q}` : `${who} attend une réponse` }
  }
  if (event.type === 'flow.waiting_you') {
    const key = str(d, 'key') ?? 'Flow'
    const step = str(d, 'step')
    return { kind: 'permission', title: 'Validation requise', body: step ? `${key} · ${step}` : key }
  }
  if (event.type === 'run.waiting_gate') {
    const key = str(d, 'ticketKey') ?? str(d, 'runId') ?? 'Run'
    const stage = str(d, 'stage')
    return { kind: 'permission', title: 'Gate en attente', body: stage ? `${key} · ${stage}` : key }
  }
  if (CI_EVENTS.has(event.type)) {
    if (d?.['relevant'] !== true) return null
    const conclusion = str(d, 'conclusion')
    const verdict =
      conclusion === 'success'
        ? 'réussie'
        : conclusion === 'failure' || conclusion === 'error'
          ? 'échouée'
          : (conclusion ?? 'terminée')
    const where = str(d, 'projectName') ?? str(d, 'repo') ?? 'Dépôt'
    const pr = num(d, 'pr')
    const name = str(d, 'title')
    const suffix = [pr !== null ? `PR #${pr}` : null, name].filter(Boolean).join(' — ')
    return { kind: 'ci', title: `CI ${verdict}`, body: suffix ? `${where} · ${suffix}` : where }
  }
  if (event.type === 'gateway.rate_limit') {
    const fiveHour = num(d, 'fiveHour')
    const sevenDay = num(d, 'sevenDay')
    const status = str(d, 'status')
    const critical =
      status === 'rejected' ||
      (fiveHour !== null && fiveHour >= CRITICAL_THRESHOLD) ||
      (sevenDay !== null && sevenDay >= CRITICAL_THRESHOLD)
    if (!critical) return { kind: 'quota', title: '', body: '', critical: false }
    const parts = [
      fiveHour !== null ? `5h : ${Math.round(fiveHour * 100)}%` : null,
      sevenDay !== null ? `7j : ${Math.round(sevenDay * 100)}%` : null,
    ].filter(Boolean)
    return { kind: 'quota', title: 'Quota critique', body: parts.length > 0 ? parts.join(' · ') : 'Limite atteinte', critical: true }
  }
  if (event.type === 'dispatcher.waiting') {
    const win = str(d, 'window')
    if (!win) return null
    const util = num(d, 'utilization')
    return {
      kind: 'quota',
      title: 'Quota critique',
      body: util !== null ? `Dispatcher en pause (${win} · ${Math.round(util * 100)}%)` : `Dispatcher en pause (${win})`,
      critical: true,
    }
  }
  return null
}

export function suppressNotificationBurst(durationMs = RECONNECT_GRACE_MS, nowMs = Date.now()): void {
  suppressUntilMs = Math.max(suppressUntilMs, nowMs + durationMs)
}

export function resetNotificationState(): void {
  cachedPrefs = null
  quotaCriticalActive = false
  recentKeys.clear()
  suppressUntilMs = 0
}

export interface NotifySender {
  isDesk?: boolean
  isAndroid?: boolean
  sendDesk?: (title: string, body: string) => Promise<void>
  sendWeb?: (title: string, body: string, tag?: string) => void
}

/** Dispatches an OS/browser notification for `event` when enabled and permitted. */
export function notifyFromEvent(event: BusEvent, sender?: NotifySender, nowMs = Date.now()): boolean {
  const payload = notificationForEvent(event)
  if (!payload) return false
  if (payload.kind === 'quota' && payload.critical === false) {
    quotaCriticalActive = false
    return false
  }
  if (nowMs < suppressUntilMs) return false
  if (event.type === 'gateway.rate_limit') {
    if (quotaCriticalActive) return false
    quotaCriticalActive = true
  }
  const dedupKey = `${event.type}:${payload.title}:${payload.body}`
  if (event.type !== 'gateway.rate_limit') {
    for (const [k, ts] of recentKeys) {
      if (nowMs - ts >= DEDUP_TTL_MS) recentKeys.delete(k)
    }
    if (recentKeys.has(dedupKey)) return false
    recentKeys.set(dedupKey, nowMs)
  }
  if (!getNotificationPrefs()[payload.kind]) return false
  const desk = sender?.isDesk ?? IS_DESK
  const android = sender?.isAndroid ?? IS_ANDROID
  if (desk) {
    void (sender?.sendDesk ?? sendDeskNotification)(payload.title, payload.body).catch(() => undefined)
    return true
  }
  if (android) return false
  if (sender?.sendWeb) {
    sender.sendWeb(payload.title, payload.body, dedupKey)
    return true
  }
  if (typeof Notification !== 'undefined' && Notification.permission === 'granted') {
    new Notification(payload.title, { body: payload.body, tag: dedupKey })
    return true
  }
  return false
}
