import { useEffect, useState } from 'react'
import { authFetch } from '../../api/auth'
import { apiBase } from '../../api/base'
import type { StreamLine, StreamLineKind } from '../../api/types'
import { Ring } from '../../lib/ring'
import { documentVisibility } from '../../lib/visibility'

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
}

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

/** The checklist of a `TodoWrite` input; undefined for any other tool. */
export function todosOf(name: string, input: unknown): StreamLine['todos'] {
  const list = name === 'TodoWrite' && typeof input === 'object' && input !== null ? (input as Record<string, unknown>)['todos'] : undefined
  if (!Array.isArray(list)) return undefined
  return list.map((item) => {
    const todo = asRecord(item)
    return { content: stringOf(todo?.['content']), status: stringOf(todo?.['status']) }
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

/** One event the daemon recorded (`GET /api/sessions/:id/stream` frame `{type: "event", event}`, `kind` is snake_case). */
function linesOfRecorded(event: Record<string, unknown>): Omit<StreamLine, 'id'>[] {
  const text = stringOf(event['text'])
  switch (event['kind']) {
    case 'text':
      return text ? [{ kind: 'text', text: clip(text, MESSAGE_MAX_CHARS) }] : []
    case 'user_message':
      return text ? [{ kind: 'user', text: clip(text, MESSAGE_MAX_CHARS) }] : []
    case 'tool_use':
      return [{ kind: 'tool', text: summariseTool(stringOf(event['name']) || 'outil', event['input']), todos: todosOf(stringOf(event['name']), event['input']) }]
    case 'question': {
      const questions = event['questions']
      const first = Array.isArray(questions) ? stringOf(asRecord(questions[0])?.['question']) : ''
      return [{ kind: 'question', text: clip(first || 'question') }]
    }
    case 'turn_end':
      return [{ kind: 'result', text: event['isError'] === true ? `Erreur : ${clip(stringOf(event['result']) || stringOf(event['subtype']) || 'tour échoué')}` : 'tour terminé' }]
    case 'error':
      return [{ kind: 'result', text: `Erreur : ${clip(stringOf(event['message']))}` }]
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
    return recorded ? linesOfRecorded(recorded) : []
  }
  if (type === 'done') return [{ kind: 'done', text: `session terminée (${String(event['status'] ?? '?')})` }]
  if (type === 'result') {
    const result = typeof event['result'] === 'string' ? event['result'] : ''
    return result ? [{ kind: 'result', text: clip(result) }] : []
  }
  if (type === 'assistant') {
    const content = asRecord(event['message'])?.['content']
    if (!Array.isArray(content)) return []
    const out: Omit<StreamLine, 'id'>[] = []
    for (const raw of content as Block[]) {
      if (raw.type === 'text' && raw.text) out.push({ kind: 'text', text: clip(raw.text) })
      else if (raw.type === 'tool_use') {
        const kind: StreamLineKind = raw.name === 'AskUserQuestion' ? 'question' : 'tool'
        out.push({ kind, text: kind === 'tool' ? summariseTool(raw.name ?? 'outil', raw.input) : (raw.name ?? 'outil'), todos: todosOf(raw.name ?? '', raw.input) })
      }
    }
    return out
  }
  if (typeof event['text'] === 'string' && event['text']) return [{ kind: 'text', text: clip(event['text']) }]
  return []
}

/** Pure ring + counter, testable without a browser. */
export class StreamBuffer {
  private readonly ring = new Ring<StreamLine>(STREAM_CAPACITY)
  private nextId = 0
  push(lines: readonly Omit<StreamLine, 'id'>[]): void {
    for (const line of lines) {
      this.ring.push({ ...line, id: this.nextId })
      this.nextId += 1
    }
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
  status: 'idle' | 'open' | 'ended' | 'unavailable'
}

const FLUSH_MS = 300

/**
 * Follows `GET /api/sessions/:id/stream` (SSE read with an authenticated `fetch`). Lines go into a bounded ring and reach React at
 * most every 300 ms; a hidden tab closes the stream (no work in the background) and a visible
 * tab reopens it (the daemon replays what was recorded). No reconnect loop on error.
 */
export function useSessionStream(sessionId: string | null, enabled: boolean): StreamState {
  const [state, setState] = useState<StreamState>({ lines: [], lastEventAt: null, lastKind: null, status: 'idle' })

  useEffect(() => {
    if (!enabled || sessionId === null) return undefined
    let controller: AbortController | null = null
    let timer: ReturnType<typeof setTimeout> | null = null
    let status: StreamState['status'] = 'open'
    let buffer = new StreamBuffer()
    let lastEventAt: number | null = null
    let lastKind: StreamLineKind | null = null

    const publish = () => {
      timer = null
      setState({ lines: buffer.snapshot(), lastEventAt, lastKind, status })
    }
    const schedule = () => {
      timer ??= setTimeout(publish, FLUSH_MS)
    }
    const close = () => {
      controller?.abort()
      controller = null
    }
    const handle = (raw: string) => {
      try {
        const data = JSON.parse(raw) as unknown
        const at = eventTime(data, Date.now())
        lastEventAt = lastEventAt === null ? at : Math.max(lastEventAt, at)
        const lines = linesOfEvent(data).map((line) => ({ ...line, at }))
        buffer.push(lines)
        lastKind = lines.at(-1)?.kind ?? null
        if (lines.some((line) => line.kind === 'done')) {
          status = 'ended'
          close()
        }
      } catch {
        return
      }
      schedule()
    }
    // `fetch` rather than `EventSource`: only `fetch` can send the `Authorization` header (the token never goes in the URL).
    const read = async (current: AbortController) => {
      const fail = () => {
        if (current.signal.aborted) return
        status = buffer.total > 0 ? 'ended' : 'unavailable'
        close()
        schedule()
      }
      try {
        const response = await authFetch(`${apiBase()}/sessions/${encodeURIComponent(sessionId)}/stream`, {
          headers: { Accept: 'text/event-stream' },
          signal: current.signal,
        })
        if (!response.ok || !response.body) return fail()
        const reader = response.body.getReader()
        const decoder = new TextDecoder()
        const parser = new SseParser()
        for (;;) {
          const { done, value } = await reader.read()
          if (done) return fail()
          if (current.signal.aborted) return
          for (const raw of parser.push(decoder.decode(value, { stream: true }))) handle(raw)
        }
      } catch {
        fail()
      }
    }
    const open = () => {
      buffer = new StreamBuffer()
      lastEventAt = null
      lastKind = null
      status = 'open'
      controller = new AbortController()
      void read(controller)
      schedule()
    }
    const onHidden = (hidden: boolean) => {
      if (hidden) {
        close()
      } else if (controller === null && status === 'open') {
        open()
      }
    }
    if (!documentVisibility.isHidden()) open()
    const unsubscribe = documentVisibility.subscribe(onHidden)
    return () => {
      unsubscribe()
      close()
      if (timer !== null) clearTimeout(timer)
    }
  }, [sessionId, enabled])

  return state
}
