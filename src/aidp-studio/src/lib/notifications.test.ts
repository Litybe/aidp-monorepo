import { afterEach, describe, expect, it, vi } from 'vitest'
import type { BusEvent } from '../api/types'
import {
  electNotifier,
  getNotificationPrefs,
  notificationForEvent,
  notifyFromEvent,
  resetNotificationState,
  setNotificationPref,
  suppressNotificationBurst,
} from './notifications'

const ev = (type: string, data: unknown, id = 1): BusEvent => ({ id, type, ts: 1000, data })

afterEach(() => {
  localStorage.clear()
  resetNotificationState()
  vi.restoreAllMocks()
})

describe('notifications', () => {
  it('maps permission, CI and critical quota SSE events', () => {
    expect(notificationForEvent(ev('session.question', { projectName: 'PixelHood', questions: ['Autoriser Bash ?'] }))).toEqual({
      kind: 'permission',
      title: 'Permission en attente',
      body: 'PixelHood : Autoriser Bash ?',
    })
    expect(notificationForEvent(ev('flow.waiting_you', { key: 'GH-42', step: 'review' }))).toEqual({
      kind: 'permission',
      title: 'Validation requise',
      body: 'GH-42 · review',
    })
    expect(notificationForEvent(ev('github.check_suite', { relevant: true, conclusion: 'failure', projectName: 'AIDP', pr: 12, title: 'CI' }))).toEqual({
      kind: 'ci',
      title: 'CI échouée',
      body: 'AIDP · PR #12 — CI',
    })
    expect(notificationForEvent(ev('github.check_suite', { relevant: false, conclusion: 'success' }))).toBeNull()
    expect(notificationForEvent(ev('github.check_run', { relevant: true, conclusion: 'success' }))).toBeNull()
    expect(notificationForEvent(ev('gateway.rate_limit', { status: 'allowed_warning', fiveHour: 0.91, sevenDay: 0.4 }))).toEqual({
      kind: 'quota',
      title: 'Quota critique',
      body: '5h : 91% · 7j : 40%',
      critical: true,
    })
    expect(notificationForEvent(ev('gateway.rate_limit', { status: 'allowed', fiveHour: 0.5, sevenDay: 0.2 }))).toEqual({
      kind: 'quota',
      title: '',
      body: '',
      critical: false,
    })
  })

  it('respects per-type preferences and deduplicates repeated critical quota events', () => {
    const sendWeb = vi.fn()
    const sendDesk = vi.fn().mockResolvedValue(undefined)
    expect(getNotificationPrefs()).toEqual({ permission: true, ci: true, quota: true })

    setNotificationPref('ci', false)
    expect(notifyFromEvent(ev('github.check_suite', { relevant: true, conclusion: 'success', repo: 'a/b' }), { isDesk: false, isAndroid: false, sendWeb })).toBe(false)
    expect(sendWeb).not.toHaveBeenCalled()

    expect(notifyFromEvent(ev('session.question', { projectName: 'P' }), { isDesk: true, isAndroid: false, sendDesk })).toBe(true)
    expect(sendDesk).toHaveBeenCalledWith('Permission en attente', 'P attend une réponse')

    const crit = ev('gateway.rate_limit', { status: 'allowed', fiveHour: 0.88, sevenDay: 0.2 })
    expect(notifyFromEvent(crit, { isDesk: false, isAndroid: false, sendWeb })).toBe(true)
    expect(notifyFromEvent(crit, { isDesk: false, isAndroid: false, sendWeb })).toBe(false)
    expect(notifyFromEvent(ev('gateway.rate_limit', { status: 'allowed', fiveHour: 0.5, sevenDay: 0.2 }), { isDesk: false, isAndroid: false, sendWeb })).toBe(false)
    expect(notifyFromEvent(crit, { isDesk: false, isAndroid: false, sendWeb })).toBe(true)
    expect(sendWeb).toHaveBeenCalledTimes(2)
  })

  it('deduplicates repeated events within TTL and suppresses reconnect bursts', () => {
    const sendWeb = vi.fn()
    const q = ev('session.question', { projectName: 'PixelHood' })
    expect(notifyFromEvent(q, { isDesk: false, isAndroid: false, sendWeb }, 10_000)).toBe(true)
    expect(notifyFromEvent(q, { isDesk: false, isAndroid: false, sendWeb }, 15_000)).toBe(false)
    expect(notifyFromEvent(q, { isDesk: false, isAndroid: false, sendWeb }, 75_000)).toBe(true)

    suppressNotificationBurst(2_000, 100_000)
    expect(notifyFromEvent(ev('flow.waiting_you', { key: 'GH-9', step: 'gate' }), { isDesk: false, isAndroid: false, sendWeb }, 100_500)).toBe(false)
    expect(notifyFromEvent(ev('flow.waiting_you', { key: 'GH-9', step: 'gate' }), { isDesk: false, isAndroid: false, sendWeb }, 102_500)).toBe(true)
  })
})

describe('electNotifier', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('lets only the elected tab keep its stream, while a notification can be shown', () => {
    vi.stubGlobal('Notification', { permission: 'granted' })
    let grant = () => {}
    const locks = { request: (_name: string, run: () => unknown) => ((grant = () => void run()), Promise.resolve()) } as unknown as LockManager
    const onElected = vi.fn()
    const keeps = electNotifier(onElected, locks)
    expect(keeps()).toBe(false)
    grant()
    expect(onElected).toHaveBeenCalledOnce()
    expect(keeps()).toBe(true)
    setNotificationPref('permission', false)
    setNotificationPref('ci', false)
    setNotificationPref('quota', false)
    expect(keeps()).toBe(false)
  })
})
