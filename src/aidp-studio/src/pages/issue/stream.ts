import { useEffect, useRef, useState } from 'react'
import { authFetch } from '../../api/auth'
import { apiBase } from '../../api/base'
import { backoffDelay } from '../../realtime/events'
import type { StreamLine, StreamLineKind, ToolCall, ToolRole } from '../../api/types'
import { Ring } from '../../lib/ring'
import { documentVisibility } from '../../lib/visibility'
import { ALLOW, isPermissionQuestion } from '../sessions/permission'

/** The stream keeps the last lines only: RAM stays flat however long a session runs. */
export const STREAM_CAPACITY = 300
/** One line is cut past this size (a tool result can be huge). */
export const LINE_MAX_CHARS = 600

/** A chat message (the agent's answer, the user's message) keeps more than a feed line. */
export const MESSAGE_MAX_CHARS = 4000

const clip = (text: string, max = LINE_MAX_CHARS): string => (text.length > max ? `${text.slice(0, max)}…` : text)

interface Block {
  type?: string
  text?: string
  name?: string
  input?: unknown
  id?: string
}

/** A tool input or result kept for the expanded view is cut here. */
export const TOOL_DETAIL_CHARS = 4000
/** A result is kept longer so a JSON one still parses for the readable view. */
const RESULT_CHARS = 20000
const RESULT_RAW_CHARS = 200_000
/** Tools that start a sub-agent: Claude `Task` / `Agent`, Hermes `delegate_task`. */
const AGENT_TOOLS = new Set(['Task', 'Agent', 'delegate_task'])
const READ_TOOLS = new Set(['Read', 'read_file'])
const SKILL_FILE = /[\\/]skills[\\/]([^\\/]+)[\\/]SKILL\.md$/i

/** Longest tool summary shown on one feed line. */
export const TOOL_SUMMARY_CHARS = 100
const TOOL_ARG_KEYS = ['file_path', 'command', 'pattern', 'path', 'url', 'description', 'prompt', 'query']

/** One line for a tool call: `Read · src/a.ts`, the first known argument clipped. */
export function summariseTool(name: string, input: unknown): string {
  const args = typeof input === 'object' && input !== null ? (input as Record<string, unknown>) : {}
  const key = TOOL_ARG_KEYS.find((candidate) => typeof args[candidate] === 'string' && args[candidate] !== '')
  if (!key) return name
  const value = String(args[key]).replace(/\s+/g, ' ').trim()
  return `${name} · ${value.length > TOOL_SUMMARY_CHARS ? `${value.slice(0, TOOL_SUMMARY_CHARS)}…` : value}`
}

/** Skill and sub-agent labels: Claude `Skill {skill}`, Hermes `skill_view {name}`, a read of `skills/<name>/SKILL.md` (agy, hermes-free); `Task {subagent_type, model, description}`, `delegate_task {tasks: [{goal}]}`. */
export function describeTool(name: string, input: unknown): { role: ToolRole; label: string } {
  const args = asRecord(input) ?? {}
  const word = (key: string) => stringOf(args[key]).replace(/\s+/g, ' ').trim()
  if (name === 'Skill' || name === 'skill_view') {
    const skill = word('skill') || word('name')
    if (skill) return { role: 'skill', label: skill }
  }
  const skillFile = READ_TOOLS.has(name) ? SKILL_FILE.exec(word('file_path') || word('path') || word('Path'))?.[1] : undefined
  if (skillFile) return { role: 'skill', label: skillFile }
  if (AGENT_TOOLS.has(name)) {
    const tasks = Array.isArray(args['tasks']) ? args['tasks'] : []
    const goal = asRecord(tasks[0])?.['goal']
    const parts = [word('subagent_type'), word('model'), word('description') || word('goal') || stringOf(goal).replace(/\s+/g, ' ').trim()]
    if (tasks.length > 1) parts.push(`(+${tasks.length - 1})`)
    return { role: 'agent', label: clip(parts.filter(Boolean).join(' · '), TOOL_SUMMARY_CHARS) }
  }
  return { role: 'tool', label: '' }
}

/** Tool name under which the Hermes provider relays a background self-improvement review. */
export const REVIEW_TOOL = 'self_improvement_review'

const REVIEW_WORDS: Record<string, string> = { patched: 'modifié', created: 'créé', written: 'écrit', removed: 'retiré', deleted: 'supprimé', updated: 'mis à jour' }
const REVIEW_LABELS: Record<string, string> = { Memory: 'Mémoire', 'User profile': 'Profil utilisateur' }

/** Hermes' English summary (`Skill 'x' patched · Memory updated`) in French: `Skill « x » modifié · Mémoire mise à jour`. */
export function reviewDetail(summary: string): string {
  return summary
    .split(' · ')
    .map((part) => {
      const skill = /^(?:📝\s*)?Skill '(.+)' (\w+)/.exec(part)
      if (skill) return `Skill « ${skill[1]} » ${REVIEW_WORDS[skill[2] ?? ''] ?? skill[2]}`
      const labelled = /^(Memory|User profile) (\w+)$/.exec(part)
      if (labelled) return `${REVIEW_LABELS[labelled[1] ?? '']} ${labelled[2] === 'updated' ? (labelled[1] === 'Memory' ? 'mise à jour' : 'mis à jour') : (REVIEW_WORDS[labelled[2] ?? ''] ?? labelled[2])}`
      return part
    })
    .join(' · ')
}

/** The `mcp_call` of the AIDP hub under any harness prefix (`mcp__hub__`, `mcp__editor_hub_<hash>__`, `mcp_hub_`). */
const HUB_CALL = /^mcp_{1,2}(?:editor_)?hub(?:_[0-9a-f]+)?_{1,2}mcp_call$/i

/** Hermes ACP records the arguments of a call as JSON text in its content block. */
function acpArguments(input: Record<string, unknown> | null): Record<string, unknown> | null {
  const content = input?.['content']
  if (!Array.isArray(content)) return input
  try {
    return asRecord(JSON.parse(stringOf(asRecord(asRecord(content[0])?.['content'])?.['text'])))
  } catch {
    return null
  }
}

/** A hub call as the direct one it stands for, so the views keyed on a tool name keep working. */
export function unwrapHubCall(name: string, input: unknown): { name: string; input: unknown } {
  const args = HUB_CALL.test(name) ? acpArguments(asRecord(input)) : null
  const server = stringOf(args?.['server'])
  const tool = stringOf(args?.['tool'])
  return server && tool ? { name: `mcp__${server}__${tool}`, input: args?.['arguments'] ?? {} } : { name, input }
}

/** A `tool` line: the one-line summary and what the expanded view shows. */
export function toolLine(called: string, raw: unknown, id?: string, parent?: string): Omit<StreamLine, 'id'> {
  const { name, input } = unwrapHubCall(called, raw)
  if (name === REVIEW_TOOL) return { kind: 'review', text: reviewDetail(stringOf(asRecord(input)?.['summary'])), parent }
  const { role, label } = describeTool(name, input)
  const text = role === 'tool' ? summariseTool(name, input) : `${name} · ${label}`
  const json = JSON.stringify(input ?? null, null, 2) ?? ''
  const tool: ToolCall = { id, name, role, label, inputText: clip(json, TOOL_DETAIL_CHARS), input }
  return { kind: 'tool', text, tool, todos: todosOf(name, input), parent }
}

/** `{id, result}` of a recorded `tool_result` frame (`content` is text or a list of `{text}` blocks); null for any other frame. */
export function resultOfEvent(data: unknown): { id: string; result: NonNullable<ToolCall['result']> } | null {
  const event = asRecord(asRecord(data)?.['event'])
  const id = stringOf(event?.['toolUseId'])
  if (event?.['kind'] !== 'tool_result' || !id) return null
  const content = event['content']
  const text = typeof content === 'string' ? content : Array.isArray(content) ? content.map((block) => stringOf(asRecord(block)?.['text'])).join('\n') : (JSON.stringify(content ?? '') ?? '')
  return { id, result: { text: clip(text, RESULT_CHARS), isError: event['isError'] === true, ...(text.length > RESULT_CHARS ? { rawText: text.slice(0, RESULT_RAW_CHARS) } : {}) } }
}

/** Model id of a recorded `system` `init` or `model` frame (what the agent really runs, e.g. `claude-sonnet-5-5`), else null. */
export function modelOfEvent(data: unknown): string | null {
  const event = asRecord(asRecord(data)?.['event'])
  const carries = event?.['kind'] === 'model' || (event?.['kind'] === 'system' && event['subtype'] === 'init')
  return carries ? stringOf(event?.['model']) || null : null
}

/** Reasoning effort carried by a recorded `system` `init` or `model` frame, else null. */
export function effortOfEvent(data: unknown): string | null {
  const event = asRecord(asRecord(data)?.['event'])
  const carries = event?.['kind'] === 'model' || (event?.['kind'] === 'system' && event['subtype'] === 'init')
  return carries ? stringOf(event?.['effort']) || null : null
}

/** Images read by a tool (`toolUseId` of an `image` line) whose call is in the stream: tool id -> paths. */
export function imagesByTool(lines: readonly StreamLine[]): Map<string, string[]> {
  const ids = new Set(lines.flatMap((line) => (line.tool?.id ? [line.tool.id] : [])))
  const map = new Map<string, string[]>()
  for (const line of lines) {
    if (line.kind !== 'image' || !line.toolUseId || !ids.has(line.toolUseId)) continue
    map.set(line.toolUseId, [...(map.get(line.toolUseId) ?? []), line.text])
  }
  return map
}

/** Sub-agent lines (`parent` = the tool use that started them) grouped under their agent line; `roots` is what stays in the main feed. */
export function groupByParent(lines: readonly StreamLine[]): { roots: StreamLine[]; children: Map<string, StreamLine[]> } {
  const owners = new Set(lines.filter((line) => line.tool?.role === 'agent' && line.tool.id).map((line) => line.tool?.id))
  const roots: StreamLine[] = []
  const children = new Map<string, StreamLine[]>()
  for (const line of lines) {
    if (line.parent && owners.has(line.parent)) children.set(line.parent, [...(children.get(line.parent) ?? []), line])
    else roots.push(line)
  }
  return { roots, children }
}

/** Transcript files listed by a Hermes `delegate_task` result (`live_transcripts: [...]`); [] when the text is no such JSON. */
export function liveTranscriptsOf(resultText: string): string[] {
  try {
    const list = asRecord(JSON.parse(resultText))?.['live_transcripts']
    return Array.isArray(list) ? list.filter((path): path is string => typeof path === 'string' && path !== '') : []
  } catch {
    return []
  }
}

/** Provider of a `provider:model` id; `custom:<name>:model` keeps both parts. */
function providerOf(id: string): string {
  const colon = id.indexOf(':')
  if (colon < 0) return ''
  const end = id.startsWith('custom:') ? id.indexOf(':', colon + 1) : colon
  return end < 0 ? id.slice(0, colon) : id.slice(0, end)
}

/** Hermes labels repeat the provider (`Antigravity Subscription DirectSDK · Gemini 3 Pro`): keep only the model part. */
export function shortModelLabel(label: string): string {
  const cut = label.lastIndexOf(' · ')
  const short = cut >= 0 ? label.slice(cut + 3).trim() : label
  return short || label
}

/** Models `provider:model` (Hermes) grouped by provider for `<optgroup>`s; null when no id carries a provider. */
export function groupByProvider<T extends { id: string }>(choices: readonly T[]): { provider: string; choices: T[] }[] | null {
  if (!choices.some((choice) => choice.id.includes(':'))) return null
  const groups = new Map<string, T[]>()
  for (const choice of choices) {
    const provider = providerOf(choice.id)
    groups.set(provider, [...(groups.get(provider) ?? []), choice])
  }
  return [...groups].map(([provider, list]) => ({ provider, choices: list }))
}

/** The checklist of a `TodoWrite` or Hermes `todo`/`todo_list` input; undefined for any other tool. */
export function todosOf(name: string, input: unknown): StreamLine['todos'] {
  const isTodoTool = name === 'TodoWrite' || name === 'todo' || name === 'todo_list'
  if (!isTodoTool || typeof input !== 'object' || input === null) return undefined
  const rec = input as Record<string, unknown>
  const list = rec['todos'] ?? rec['tasks'] ?? rec['items']
  if (!Array.isArray(list)) return undefined
  return list.map((item) => {
    const todo = asRecord(item)
    return {
      content: stringOf(todo?.['content']) || stringOf(todo?.['subject']) || stringOf(todo?.['title']),
      status: stringOf(todo?.['status']) || 'pending',
    }
  })
}

/** Epoch ms of a session event: the daemon stamps `ts` on every event it records. */
export function eventTime(data: unknown, fallback: number): number {
  const ts = typeof data === 'object' && data !== null ? (data as Record<string, unknown>)['ts'] : undefined
  return typeof ts === 'number' && Number.isFinite(ts) ? ts : fallback
}

const asRecord = (value: unknown): Record<string, unknown> | null =>
  typeof value === 'object' && value !== null ? (value as Record<string, unknown>) : null

const stringOf = (value: unknown): string => (typeof value === 'string' ? value : '')

type ChatQuestion = NonNullable<StreamLine['questions']>[number]

/** A question header is a short label (`AskUserQuestion` caps it at 12 chars). */
const HEADER_CHARS = 40
/** What a permission prompt asks for (tool name, then its input) is cut here in the chat. */
const PERMISSION_DETAIL_CHARS = 200

/** The questions of a recorded `question` event or an `AskUserQuestion` input, cut to what the chat shows (no options). */
export function questionsOf(value: unknown): ChatQuestion[] {
  if (!Array.isArray(value)) return []
  return value.flatMap((raw): ChatQuestion[] => {
    const rec = asRecord(raw)
    const question = stringOf(rec?.['question'])
    if (!rec || !question) return []
    const header = stringOf(rec['header'])
    const options: unknown[] = Array.isArray(rec['options']) ? rec['options'] : []
    const allow = isPermissionQuestion(question) ? options.map(asRecord).find((option) => option?.['label'] === ALLOW) : undefined
    const detail = stringOf(allow?.['description'])
    return [{ question: clip(question), ...(header ? { header: clip(header, HEADER_CHARS) } : {}), ...(detail ? { detail: clip(detail, PERMISSION_DETAIL_CHARS) } : {}) }]
  })
}

/** A `question` line: every question, and the id the user's reply carries. */
function questionLine(questions: unknown, id: string, fallback: string): Omit<StreamLine, 'id'> {
  const list = questionsOf(questions)
  return { kind: 'question', text: list[0]?.question ?? clip(fallback), ...(list.length > 0 ? { questions: list } : {}), ...(id ? { toolUseId: id } : {}) }
}

/** The user's reply a recorded `user_reply` event carries (`answers: {question: {answer}}`): the id of its question line and each answer. */
export function replyOfEvent(data: unknown): { id: string; answers: Record<string, string> } | null {
  const event = asRecord(data)
  const recorded = event?.['type'] === 'event' ? asRecord(event['event']) : null
  if (recorded?.['kind'] !== 'user_reply') return null
  const id = stringOf(recorded['toolUseId'])
  const given = asRecord(recorded['answers'])
  if (!id || !given) return null
  const answers: Record<string, string> = {}
  // Keys are cut like the questions of the line, so they still match.
  for (const [question, value] of Object.entries(given)) answers[clip(question)] = clip(typeof value === 'string' ? value : stringOf(asRecord(value)?.['answer']), MESSAGE_MAX_CHARS)
  return { id, answers }
}

/** One event the daemon recorded (`GET /api/sessions/:id/stream` frame `{type: "event", event}`, `kind` is snake_case). */
function linesOfRecorded(event: Record<string, unknown>): Omit<StreamLine, 'id'>[] {
  const text = stringOf(event['text'])
  const parent = stringOf(event['parentToolUseId']) || undefined
  switch (event['kind']) {
    case 'text':
      return text ? [{ kind: 'text', text: clip(text, MESSAGE_MAX_CHARS) }] : []
    case 'user_message':
      return text ? [{ kind: 'user', text: clip(text, MESSAGE_MAX_CHARS) }] : []
    case 'tool_use':
      return [toolLine(stringOf(event['name']) || 'outil', event['input'], stringOf(event['toolUseId']) || undefined, parent)]
    case 'image': {
      const path = stringOf(event['path'])
      return path ? [{ kind: 'image', text: path, ...(stringOf(event['toolUseId']) ? { toolUseId: stringOf(event['toolUseId']) } : {}) }] : []
    }
    case 'question':
      return [questionLine(event['questions'], stringOf(event['toolUseId']), 'question')]
    case 'turn_end':
      return event['isError'] === true ? [{ kind: 'result', isError: true, text: `Erreur : ${clip(stringOf(event['result']) || stringOf(event['subtype']) || 'tour échoué')}` }] : []
    case 'error':
      return [{ kind: 'result', isError: true, text: `Erreur : ${clip(stringOf(event['message']) || text || 'erreur inconnue')}` }]
    default:
      return []
  }
}

/** Turns one stream frame (the daemon's recorded events, or stream-json as it forwards it) into display lines. */
export function linesOfEvent(data: unknown): Omit<StreamLine, 'id'>[] {
  const event = asRecord(data)
  if (!event) return []
  const type = event['type']
  if (type === 'event') {
    const recorded = asRecord(event['event'])
    return recorded ? linesOfRecorded(recorded).map((line) => (line.parent || !stringOf(recorded['parentToolUseId']) ? line : { ...line, parent: stringOf(recorded['parentToolUseId']) })) : []
  }
  if (type === 'done') return [{ kind: 'done', text: `session terminée (${String(event['status'] ?? '?')})` }]
  if (type === 'result') {
    const result = typeof event['result'] === 'string' ? event['result'] : ''
    if (event['is_error'] === true) return [{ kind: 'result', isError: true, text: `Erreur : ${clip(result || stringOf(event['subtype']) || 'tour échoué')}` }]
    return result ? [{ kind: 'result', text: clip(result) }] : []
  }
  if (type === 'assistant') {
    const content = asRecord(event['message'])?.['content']
    if (!Array.isArray(content)) return []
    const out: Omit<StreamLine, 'id'>[] = []
    for (const raw of content as Block[]) {
      if (raw.type === 'text' && raw.text) out.push({ kind: 'text', text: clip(raw.text) })
      else if (raw.type === 'tool_use') {
        out.push(raw.name === 'AskUserQuestion' ? questionLine(asRecord(raw.input)?.['questions'], raw.id ?? '', raw.name) : toolLine(raw.name ?? 'outil', raw.input, raw.id))
      }
    }
    return out
  }
  if (typeof event['text'] === 'string' && event['text']) return [{ kind: 'text', text: clip(event['text']) }]
  return []
}

/** An image a text cites, as opposed to one a tool returned. */
const isCitedImage = (line: StreamLine): boolean => line.kind === 'image' && !line.toolUseId

/** Pure ring + counter, testable without a browser. */
export class StreamBuffer {
  private readonly ring = new Ring<StreamLine>(STREAM_CAPACITY)
  private nextId = 0
  push(lines: readonly Omit<StreamLine, 'id'>[]): void {
    for (const line of lines) {
      // Hermes streams text in chunks cut mid-word: glue consecutive `text` lines into one bubble (new object, memoised rows redraw).
      const prev = this.ring.last()
      if (line.kind === 'text' && prev?.kind === 'text' && prev.parent === line.parent) {
        this.ring.replaceLast(() => true, (p) => ({ ...p, text: p.text + line.text }))
        continue
      }
      // An image the text cites lands mid-word: the line being written goes on below it, uncut (above when nothing was written before that line).
      const cited = line.kind === 'text' && prev && isCitedImage(prev) ? this.ring.toArray().findLast((l) => !isCitedImage(l)) : undefined
      if (cited?.kind === 'text' && cited.parent === line.parent) {
        const cut = cited.text.lastIndexOf('\n') + 1
        const alone = cited.text.slice(0, cut).trim() === ''
        this.ring.replaceLast((l) => l === cited, (p) => ({ ...p, text: alone ? p.text + line.text : p.text.slice(0, cut) }))
        if (alone) continue
        this.ring.push({ ...line, text: cited.text.slice(cut) + line.text, id: this.nextId })
        this.nextId += 1
        continue
      }
      this.ring.push({ ...line, id: this.nextId })
      this.nextId += 1
    }
  }
  /** Pairs a tool result with its call (new line object, so memoised rows redraw); false when the call already left the ring. */
  attach(id: string, result: NonNullable<ToolCall['result']>): boolean {
    return this.ring.replaceLast(
      (line) => line.tool?.id === id,
      (line) => ({ ...line, tool: { ...(line.tool as ToolCall), result } }),
    )
  }
  /** Pairs the user's reply with its question line (new line object); when the question already left the ring, the reply gets a line of its own. */
  answer(id: string, answers: Record<string, string>, at?: number): void {
    if (this.ring.replaceLast((line) => line.kind === 'question' && line.toolUseId === id, (line) => ({ ...line, answers }))) return
    const questions = Object.keys(answers).map((question) => ({ question }))
    this.push([{ kind: 'question', text: questions[0]?.question ?? 'question', toolUseId: id, questions, answers, ...(at === undefined ? {} : { at }) }])
  }
  snapshot(): StreamLine[] {
    return this.ring.toArray()
  }
  get total(): number {
    return this.nextId
  }
}

/**
 * Minimal SSE reader: `push` takes decoded chunks (cut anywhere, even mid-line) and returns the
 * `data` of each completed event. Comments (`: ping`) and other fields are ignored: the daemon
 * only sends `data: <json>` frames separated by a blank line.
 */
export class SseParser {
  private pending = ''
  push(chunk: string): string[] {
    this.pending += chunk
    const blocks = this.pending.split(/\r?\n\r?\n/)
    this.pending = blocks.pop() ?? ''
    const out: string[] = []
    for (const block of blocks) {
      const data = block
        .split(/\r?\n/)
        .filter((line) => line.startsWith('data:'))
        .map((line) => line.slice(line.startsWith('data: ') ? 6 : 5))
      if (data.length > 0) out.push(data.join('\n'))
    }
    return out
  }
}

export interface StreamState {
  lines: StreamLine[]
  /** Epoch ms of the last event received (null before the first). */
  lastEventAt: number | null
  /** Kind of the last event (null when it shows no line, e.g. a tool result): `question` means the agent waits for an answer. */
  lastKind: StreamLineKind | null
  /** True once the last turn ended (success shows no line) and nothing new was said since. */
  turnEnded: boolean
  /** Model the main agent runs, from the last `init` event (null before it, or when the provider sends none). */
  model: string | null
  /** Reasoning effort from the last event that carries one (null before it). */
  effort: string | null
  /** Distinct skills loaded and sub-agents started since the stream opened (the line ring only keeps the last ones). */
  skills: string[]
  agents: number
  status: 'idle' | 'open' | 'ended' | 'unavailable'
}

const FLUSH_MS = 300

/**
 * Follows `GET /api/sessions/:id/stream` (SSE read with an authenticated `fetch`). Lines go into a bounded ring and reach React at
 * most every 300 ms; a hidden tab closes the stream and a visible tab reopens it. Drops reconnect with backoff until a `done`
 * line arrives; 4xx responses mark the stream `unavailable` without retrying. An ended stream reopens when `live` turns true again:
 * a session is relaunched under its own id.
 */
export function useSessionStream(sessionId: string | null, enabled: boolean, live = false): StreamState {
  const [state, setState] = useState<StreamState>({ lines: [], lastEventAt: null, lastKind: null, turnEnded: false, model: null, effort: null, skills: [], agents: 0, status: 'idle' })
  const reopen = useRef<() => void>(undefined)

  useEffect(() => {
    if (!enabled || sessionId === null) return undefined
    let controller: AbortController | null = null
    let timer: ReturnType<typeof setTimeout> | null = null
    let retryTimer: ReturnType<typeof setTimeout> | null = null
    let status: StreamState['status'] = 'open'
    let buffer = new StreamBuffer()
    let displayed: StreamLine[] = []
    let reconnecting = false
    let finished = false
    let attempts = 0
    let lastEventAt: number | null = null
    let lastKind: StreamLineKind | null = null
    let turnEnded = false
    let model: string | null = null
    let effort: string | null = null
    let skills = new Set<string>()
    let agents = 0

    const publish = () => {
      timer = null
      const lines = reconnecting && buffer.total < displayed.length ? displayed : buffer.snapshot()
      if (lines !== displayed) displayed = lines
      setState({ lines, lastEventAt, lastKind, turnEnded, model, effort, skills: [...skills], agents, status })
    }
    const schedule = () => {
      timer ??= setTimeout(publish, FLUSH_MS)
    }
    const clearRetry = () => {
      if (retryTimer !== null) {
        clearTimeout(retryTimer)
        retryTimer = null
      }
    }
    const close = () => {
      controller?.abort()
      controller = null
    }
    const scheduleReconnect = () => {
      if (finished) return
      attempts += 1
      if (documentVisibility.isHidden()) return
      clearRetry()
      retryTimer = setTimeout(() => {
        retryTimer = null
        if (!finished && !documentVisibility.isHidden()) open(displayed.length > 0)
      }, backoffDelay(attempts))
    }
    const handle = (raw: string) => {
      try {
        const data = JSON.parse(raw) as unknown
        const at = eventTime(data, Date.now())
        lastEventAt = lastEventAt === null ? at : Math.max(lastEventAt, at)
        const lines = linesOfEvent(data).map((line) => ({ ...line, at }))
        buffer.push(lines)
        if (buffer.total > displayed.length) attempts = 0
        const outcome = resultOfEvent(data)
        if (outcome) buffer.attach(outcome.id, outcome.result)
        const reply = replyOfEvent(data)
        if (reply) buffer.answer(reply.id, reply.answers, at)
        model = modelOfEvent(data) ?? model
        effort = effortOfEvent(data) ?? effort
        for (const line of lines) {
          if (line.tool?.role === 'skill') skills.add(line.tool.label)
          else if (line.tool?.role === 'agent') agents += 1
        }
        lastKind = lines.at(-1)?.kind ?? null
        if (lines.length > 0) turnEnded = lastKind === 'result' || lastKind === 'done'
        const event = asRecord(asRecord(data)?.['event'])
        // `continues`: messages held during this turn start the next one at once.
        if (event?.['kind'] === 'turn_end') turnEnded = event['continues'] !== true
        if (lines.some((line) => line.kind === 'done')) {
          finished = true
          reconnecting = false
          status = 'ended'
          clearRetry()
          close()
        } else if (reconnecting && buffer.total >= displayed.length) {
          reconnecting = false
        }
      } catch {
        return
      }
      schedule()
    }
    // `fetch` rather than `EventSource`: only `fetch` can send the `Authorization` header (the token never goes in the URL).
    const read = async (current: AbortController) => {
      const fail = (unavailable: boolean) => {
        if (current.signal.aborted) return
        close()
        if (unavailable) {
          finished = true
          reconnecting = false
          status = 'unavailable'
          clearRetry()
          schedule()
          return
        }
        reconnecting = displayed.length > 0
        scheduleReconnect()
        schedule()
      }
      try {
        const response = await authFetch(`${apiBase()}/sessions/${encodeURIComponent(sessionId)}/stream`, {
          headers: { Accept: 'text/event-stream' },
          signal: current.signal,
        })
        if (!response.ok || !response.body) {
          const clientError = response.status >= 400 && response.status < 500
          return fail(clientError)
        }
        const reader = response.body.getReader()
        const decoder = new TextDecoder()
        const parser = new SseParser()
        for (;;) {
          const { done, value } = await reader.read()
          if (done) return fail(false)
          if (current.signal.aborted) return
          for (const raw of parser.push(decoder.decode(value, { stream: true }))) handle(raw)
        }
      } catch {
        fail(false)
      }
    }
    const open = (keepDisplayed = false) => {
      reconnecting = keepDisplayed
      buffer = new StreamBuffer()
      skills = new Set()
      agents = 0
      if (!keepDisplayed) {
        displayed = []
        lastEventAt = null
        lastKind = null
        turnEnded = false
        model = null
        effort = null
      }
      status = 'open'
      controller = new AbortController()
      void read(controller)
      schedule()
    }
    const onHidden = (hidden: boolean) => {
      if (hidden) {
        clearRetry()
        close()
      } else if (!finished && controller === null && retryTimer === null) {
        open(displayed.length > 0)
      }
    }
    reopen.current = () => {
      if (status !== 'ended') return
      finished = false
      attempts = 0
      if (!documentVisibility.isHidden()) open(displayed.length > 0)
    }
    if (!documentVisibility.isHidden()) open(false)
    const unsubscribe = documentVisibility.subscribe(onHidden)
    return () => {
      finished = true
      unsubscribe()
      clearRetry()
      close()
      if (timer !== null) clearTimeout(timer)
    }
  }, [sessionId, enabled])

  useEffect(() => {
    if (live) reopen.current?.()
  }, [live])

  return state
}
