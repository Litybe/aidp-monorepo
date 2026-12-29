import { describe, expect, it } from 'vitest'
import type { Automation } from '../../api/generated/Automation'
import { automationBody, blankForm, formOf, scheduleLabel, triggerLabel } from './automationForm'

const projects = [{ id: 'p', name: 'P', path: 'W:/p', runsCount: 0 }]
const saved = (patch: Pick<Automation, 'trigger' | 'action'>): Automation => ({ id: 'a', name: 'n', enabled: true, createdAt: '', updatedAt: '', nextRunAt: null, runCount: 0, ...patch })
const roundTrip = (automation: Automation) => automationBody(formOf(automation, projects), automation, projects)

describe('automationBody', () => {
  it('keeps what the form does not show', () => {
    const event = saved({
      trigger: { kind: 'event', on: ['flow.ended'], filter: { status: 'failed' } },
      action: { kind: 'command', program: 'bash', args: ['-c', 'a\nb', ''], cwd: 'D:/elsewhere', env: { K: 'V' }, timeoutSeconds: 5 },
    })
    expect(roundTrip(event)).toEqual({ name: 'n', trigger: event.trigger, action: event.action })
    const cron = saved({
      trigger: { kind: 'cron', expr: '30 8 * * *', timezone: 'Europe/Paris' },
      action: { kind: 'launch', projectId: 'p', templateId: 't', inputs: { a: 'b' }, maxBudgetUsd: 3, autonomous: true },
    })
    expect(formOf(cron, projects)).toMatchObject({ when: 'daily', time: '08:30' })
    expect(roundTrip(cron)).toEqual({ name: 'n', trigger: cron.trigger, action: cron.action })
    const hidden = saved({ trigger: { kind: 'webhook' }, action: { kind: 'webhook', url: 'https://x', headers: { h: 'v' } } })
    expect(roundTrip(hidden)).toEqual({ name: 'n', trigger: hidden.trigger, action: hidden.action })
  })

  it('builds each trigger and action, and refuses an incomplete form', () => {
    const form = { ...blankForm('p'), name: 'x', prompt: 'go' }
    expect(automationBody(form, undefined, projects)).toEqual({ name: 'x', trigger: { kind: 'cron', expr: '0 9 * * *' }, action: { kind: 'prompt', projectId: 'p', prompt: 'go' } })
    expect(automationBody({ ...form, when: 'every', action: 'command', command: 'python\nscript.py' }, undefined, projects)).toEqual({
      name: 'x',
      trigger: { kind: 'every', minutes: 20 },
      action: { kind: 'command', program: 'python', args: ['script.py'], cwd: 'W:/p' },
    })
    expect(automationBody({ ...form, action: 'launch', templateId: 't' }, undefined, projects)?.action).toEqual({ kind: 'launch', projectId: 'p', templateId: 't', autonomous: false })
    for (const patch of [{ name: ' ' }, { prompt: '' }, { projectId: '' }, { when: 'cron' as const }, { when: 'event' as const, events: [] }]) {
      expect(automationBody({ ...form, ...patch }, undefined, projects)).toBeNull()
    }
  })

  it('labels a trigger in French', () => {
    expect(triggerLabel({ kind: 'cron', expr: '5 7 * * *' })).toBe('Chaque jour à 07:05')
    expect(triggerLabel({ kind: 'event', on: ['flow.ended'] })).toBe('À la fin d’un flow')
    expect(scheduleLabel('every 20m')).toBe('Toutes les 20 min')
    expect(scheduleLabel('0 9 * * *')).toBe('Chaque jour à 09:00')
    expect(scheduleLabel('every 2h')).toBe('every 2h')
  })
})
