import { afterEach, describe, expect, it, vi } from 'vitest'
import type { BusEvent } from '../api/types'
import {
  getNotificationPrefs,
  notificationForEvent,
  notifyFromEvent,
  resetNotificationState,
  setNotificationPref,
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
    expect(notifyFromEvent(ev('github.workflow_run', { relevant: true, conclusion: 'success', repo: 'a/b' }), { isDesk: false, isAndroid: false, sendWeb })).toBe(false)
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
})
