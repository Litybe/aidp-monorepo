import type { Action } from '../../api/generated/Action'
import type { Automation } from '../../api/generated/Automation'
import type { Trigger } from '../../api/generated/Trigger'
import type { Project } from '../../api/types'

/** `keep`: a trigger or an action the form cannot show (webhook, date…), sent back untouched. */
export interface AutomationForm {
  name: string
  when: 'every' | 'daily' | 'cron' | 'event' | 'keep'
  minutes: string
  time: string
  expr: string
  events: string[]
  action: 'prompt' | 'launch' | 'command' | 'keep'
  prompt: string
  templateId: string
  /** Program, then one argument per line. */
  command: string
  projectId: string
}

const DAILY = /^(\d{1,2}) (\d{1,2}) \* \* \*$/
const pad = (value: string) => value.padStart(2, '0')

const commandText = (action: Extract<Action, { kind: 'command' }>) => [action.program, ...action.args].join('\n')

const projectOfFolder = (projects: readonly Project[], cwd: string | undefined) => projects.find((project) => project.path === cwd)?.id ?? ''

function projectOf(action: Action, projects: readonly Project[]): string {
  if (action.kind === 'prompt' || action.kind === 'launch') return action.projectId
  return action.kind === 'command' ? projectOfFolder(projects, action.cwd) : ''
}

export function blankForm(projectId: string): AutomationForm {
  return { name: '', when: 'daily', minutes: '20', time: '09:00', expr: '', events: ['flow.ended'], action: 'prompt', prompt: '', templateId: '', command: '', projectId }
}

export function formOf({ name, trigger, action }: Automation, projects: readonly Project[]): AutomationForm {
  const form: AutomationForm = { ...blankForm(projectOf(action, projects)), name, when: 'keep', action: 'keep' }
  if (trigger.kind === 'every') Object.assign(form, { when: 'every', minutes: String(trigger.minutes) })
  if (trigger.kind === 'event') Object.assign(form, { when: 'event', events: trigger.on })
  if (trigger.kind === 'cron') {
    const daily = DAILY.exec(trigger.expr)
    Object.assign(form, daily ? { when: 'daily', time: `${pad(daily[2] ?? '')}:${pad(daily[1] ?? '')}` } : { when: 'cron' }, { expr: trigger.expr })
  }
  if (action.kind === 'prompt') Object.assign(form, { action: 'prompt', prompt: action.prompt })
  if (action.kind === 'launch') Object.assign(form, { action: 'launch', templateId: action.templateId })
  if (action.kind === 'command') Object.assign(form, { action: 'command', command: commandText(action) })
  return form
}

function triggerOf(form: AutomationForm, previous: Trigger | undefined): Trigger | undefined {
  const cron = (expr: string): Trigger => ({ ...(previous?.kind === 'cron' ? previous : {}), kind: 'cron', expr })
  switch (form.when) {
    case 'every':
      return Number(form.minutes) > 0 ? { kind: 'every', minutes: Number(form.minutes) } : undefined
    case 'daily': {
      const [hour, minute] = form.time.split(':')
      return hour && minute ? cron(`${Number(minute)} ${Number(hour)} * * *`) : undefined
    }
    case 'cron':
      return form.expr.trim() ? cron(form.expr.trim()) : undefined
    case 'event':
      return form.events.length ? { ...(previous?.kind === 'event' ? previous : {}), kind: 'event', on: form.events } : undefined
    case 'keep':
      return previous
  }
}

function actionOf(form: AutomationForm, previous: Action | undefined, projects: readonly Project[]): Action | undefined {
  const { projectId } = form
  switch (form.action) {
    case 'prompt':
      return projectId && form.prompt.trim() ? { ...(previous?.kind === 'prompt' ? previous : {}), kind: 'prompt', projectId, prompt: form.prompt } : undefined
    case 'launch': {
      if (!projectId || !form.templateId) return undefined
      // Engine, target and inputs belong to the pipeline: another pipeline starts without them.
      const same = previous?.kind === 'launch' && previous.templateId === form.templateId
      const kept = previous?.kind === 'launch' ? (same ? previous : { ...previous, engine: undefined, target: undefined, inputs: undefined }) : { autonomous: false }
      return { ...kept, kind: 'launch', projectId, templateId: form.templateId } as Action
    }
    case 'command': {
      const old = previous?.kind === 'command' ? previous : undefined
      const [program, ...args] = form.command.split('\n').filter((line) => line.trim() !== '')
      if (!program) return undefined
      // Untouched text keeps the exact arguments (empty or multi-line ones included).
      const line = old && commandText(old) === form.command ? { program: old.program, args: old.args } : { program: program.trim(), args }
      const moved = !old || projectId !== projectOfFolder(projects, old.cwd)
      const cwd = moved ? projects.find((project) => project.id === projectId)?.path : old.cwd
      return { ...old, kind: 'command', ...line, cwd } as Action
    }
    case 'keep':
      return previous
  }
}

/**
 * The body to send, or null while the form is incomplete. On an update the daemon replaces only the keys sent
 * (description, delivery and the switch stay); inside `trigger` and `action` the hidden fields are copied over.
 */
export function automationBody(form: AutomationForm, previous: Automation | undefined, projects: readonly Project[]) {
  const name = form.name.trim()
  const trigger = triggerOf(form, previous?.trigger)
  const action = actionOf(form, previous?.action, projects)
  return name && trigger && action ? { name, trigger, action } : null
}

const EVENT_LABELS: Record<string, string> = { 'flow.ended': 'À la fin d’un flow', 'session.ended': 'À la fin d’une session', 'github.pull_request': 'Sur une pull request' }

export function triggerLabel(trigger: Trigger): string {
  switch (trigger.kind) {
    case 'every':
      return `Toutes les ${trigger.minutes} min`
    case 'cron': {
      const daily = DAILY.exec(trigger.expr)
      return daily ? `Chaque jour à ${pad(daily[2] ?? '')}:${pad(daily[1] ?? '')}` : trigger.expr
    }
    case 'event':
      return trigger.on.map((event) => EVENT_LABELS[event] ?? event).join(', ')
    case 'at':
      return 'Une fois'
    case 'webhook':
      return 'Webhook'
  }
}

/** A Hermes schedule (`every 20m`, a cron expression) worded like an AIDP trigger. */
export function scheduleLabel(schedule: string): string {
  const every = /^every (\d+)m$/.exec(schedule)
  return triggerLabel(every ? { kind: 'every', minutes: Number(every[1]) } : { kind: 'cron', expr: schedule })
}

/** The stored form of a trigger, for the detail of a row. */
export function triggerRaw(trigger: Trigger): string {
  switch (trigger.kind) {
    case 'every':
      return `every ${trigger.minutes} min`
    case 'cron':
      return [trigger.expr, trigger.timezone].filter(Boolean).join(' · ')
    case 'event':
      return [trigger.on.join(', '), ...Object.entries(trigger.filter ?? {}).map(([key, value]) => `${key}=${value}`)].join(' · ')
    case 'at':
      return trigger.iso
    case 'webhook':
      return 'webhook'
  }
}
