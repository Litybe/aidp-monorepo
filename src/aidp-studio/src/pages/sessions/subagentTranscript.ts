import type { SubagentUsage } from '../../api/generated/SubagentUsage'

export type TranscriptEntryKind = 'user' | 'start' | 'tool' | 'result' | 'think' | 'assistant' | 'final' | 'warn' | 'error'

export interface TranscriptEntry {
  ts: string
  kind: TranscriptEntryKind
  tool?: string | undefined
  target: string
  duration?: string | undefined
  status?: 'ok' | 'err' | undefined
}

export interface ParsedTranscript {
  meta: Record<string, string>
  entries: TranscriptEntry[]
}

const SEP_LINE = /^=+$/
const HEADER_DELEGATION = /^delegation:\s*(\S+)(?:\s+task:\s*(\S+))?$/
const HEADER_KV = /^(delegation|task|goal|started):\s*(.*)$/
const ENTRY_LINE = /^(\d{2}:\d{2}:\d{2})\s+(user|start|tool|result|think|assistant|final|warn|error)\s*\|\s*(.*)$/
const TOOL_CALL = /^->\s*([\w.:-]+)\((.*)\)\s*$/
const RESULT_CALL = /^([\w.:-]+)\s+(ok|err|error|failed)\s+([\d.]+s):\s*(.*)$/i
const FINAL_META = /^status=([^\s]+)(?:\s+duration=([^\s]+))?(?:\s+summary:\s*(.*))?$/

/** Parses a Hermes `task-N.log` transcript into header metadata and structured rows, pairing tool calls with their result duration/status. */
export function parseSubagentTranscript(text: string): ParsedTranscript {
  const lines = text.split(/\r?\n/)
  const meta: Record<string, string> = {}
  const entries: TranscriptEntry[] = []
  let inHeader = true

  for (const raw of lines) {
    const line = raw.trimEnd()
    if (inHeader) {
      if (SEP_LINE.test(line.trim())) {
        inHeader = false
        continue
      }
      const deleg = HEADER_DELEGATION.exec(line)
      if (deleg?.[1]) {
        meta['delegation'] = deleg[1]
        if (deleg[2] !== undefined) meta['task'] = deleg[2]
        continue
      }
      const kv = HEADER_KV.exec(line)
      if (kv?.[1] && kv[2] !== undefined) meta[kv[1]] = kv[2].trim()
      continue
    }
    const match = ENTRY_LINE.exec(line)
    if (!match) continue
    const ts = match[1] ?? ''
    const kind = match[2] as TranscriptEntryKind
    const body = (match[3] ?? '').trim()

    if (kind === 'tool') {
      const call = TOOL_CALL.exec(body)
      entries.push({ ts, kind, tool: call?.[1] ?? 'tool', target: call?.[2] ?? body })
      continue
    }
    if (kind === 'result') {
      const res = RESULT_CALL.exec(body)
      if (res?.[1] && res[2] && res[3]) {
        const status: 'ok' | 'err' = res[2].toLowerCase() === 'ok' ? 'ok' : 'err'
        const prev = entries.findLast((e) => e.kind === 'tool' && e.tool === res[1] && !e.duration)
        if (prev) {
          prev.status = status
          prev.duration = res[3]
          continue
        }
        entries.push({ ts, kind, tool: res[1], target: res[4] ?? '', duration: res[3], status })
        continue
      }
      entries.push({ ts, kind, target: body })
      continue
    }
    if (kind === 'final') {
      if (body.startsWith('end ')) continue
      const fin = FINAL_META.exec(body)
      if (fin?.[1]) {
        const status: 'ok' | 'err' = fin[1] === 'completed' ? 'ok' : 'err'
        entries.push({ ts, kind, tool: fin[1], target: fin[3] ?? '', duration: fin[2], status })
        continue
      }
    }
    entries.push({ ts, kind, target: body })
  }
  return { meta, entries }
}

const MATCH_WINDOW_MS = 5_000

/** Local `YYYY-MM-DD HH:MM:SS` timestamp of a transcript header as epoch ms, or null. */
export function parseHeaderStartedMs(started: string | undefined): number | null {
  if (!started) return null
  const iso = started.trim().replace(' ', 'T')
  const ms = Date.parse(iso)
  return Number.isNaN(ms) ? null : ms
}

export interface MatchedSubagentUsage {
  inputTokens: number
  outputTokens: number
  cacheReadTokens: number
  cacheWriteTokens: number
  costUsd: number
  /** True when multiple sibling child sessions shared the same start second without a unique model match. */
  isBatch: boolean
  batchCount: number
}

/** Matches a sub-agent row to its child session usage row(s) by start timestamp (and raw model name when disambiguating a batch). */
export function matchSubagentUsage(
  usages: readonly SubagentUsage[],
  anchorMs: number | null,
  model: string | null,
): MatchedSubagentUsage | null {
  if (usages.length === 0 || anchorMs === null) return null
  const near = usages.filter((u) => u.startedAt !== null && Math.abs(u.startedAt - anchorMs) <= MATCH_WINDOW_MS)
  if (near.length === 0) return null
  let chosen = near
  if (near.length > 1 && model) {
    const bare = model.split(' · ')[0]?.trim()
    const byModel = bare ? near.filter((u) => u.model === bare) : []
    if (byModel.length > 0) chosen = byModel
  }
  const first = chosen[0]!
  if (chosen.length === 1) {
    return {
      inputTokens: first.inputTokens,
      outputTokens: first.outputTokens,
      cacheReadTokens: first.cacheReadTokens,
      cacheWriteTokens: first.cacheWriteTokens,
      costUsd: first.costUsd,
      isBatch: false,
      batchCount: 1,
    }
  }
  return {
    inputTokens: chosen.reduce((s, u) => s + u.inputTokens, 0),
    outputTokens: chosen.reduce((s, u) => s + u.outputTokens, 0),
    cacheReadTokens: chosen.reduce((s, u) => s + u.cacheReadTokens, 0),
    cacheWriteTokens: chosen.reduce((s, u) => s + u.cacheWriteTokens, 0),
    costUsd: chosen.reduce((s, u) => s + u.costUsd, 0),
    isBatch: true,
    batchCount: chosen.length,
  }
}
