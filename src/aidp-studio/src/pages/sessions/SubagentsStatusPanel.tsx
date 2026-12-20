import { useId, useState } from 'react'
import type { SessionActivity } from '../../api/generated/SessionActivity'
import type { StreamLine } from '../../api/types'
import { apiPost, routes, useApiAction } from '../../api/actions'
import { Icon } from '../../components/ui/Icon'
import { liveTranscriptsOf } from '../issue/stream'
import { TranscriptView } from './SessionDetails'

export type SubagentState = 'running' | 'done' | 'blocked' | 'failed'

export interface SubagentRow {
  id: string
  label: string
  state: SubagentState
  transcript: string | null
  result: string | null
  startedAt: number | null
  /** Last tool or message of the sub-agent, when the feed carries it. */
  activity: string | null
  /** Model (and effort) really used: the activity's while running, the model of the `Task N:` lines of the result once done. */
  model: string | null
}

const BLOCKED = /bloqu|blocked/i

const modelLabel = (model: string | null | undefined, effort: string | null | undefined): string | null => (model ? (effort ? `${model} · ${effort}` : model) : null)

/** Models of a finished Hermes `delegate_task`, from its text lines `Task N: STATUS (MODEL, 12.3s)`, deduplicated. */
const TASK_LINE = /^\W*Task \d+: [^(\n]*\((.+),\s*[\d.]+s\)\s*$/gm
function resultModels(text: string): string | null {
  const models = [...text.matchAll(TASK_LINE)].map((m) => (m[1] ?? '').trim()).filter(Boolean)
  return models.length ? [...new Set(models)].join(', ') : null
}

/** One row per sub-agent: those of the feed (`tool.role === 'agent'`), plus running ones only the activity endpoint knows. */
export function subagentRows(lines: readonly StreamLine[], activity: SessionActivity | undefined): SubagentRow[] {
  const subagents = activity?.subagents ?? []
  const known = new Map(subagents.map((s) => [s.id, s]))
  const byPath = new Map(subagents.filter((s) => s.transcriptPath).map((s) => [normalizePath(s.transcriptPath!), s]))
  const claimed = new Set<string>()
  const rows: SubagentRow[] = []
  for (const line of lines) {
    const tool = line.tool
    if (tool?.role !== 'agent') continue
    const id = tool.id ?? String(line.id)
    const state: SubagentState = !tool.result ? 'running' : !tool.result.isError ? 'done' : BLOCKED.test(tool.result.text) ? 'blocked' : 'failed'
    const last = lines.findLast((child) => child.parent === id)
    const label = tool.label || tool.name
    const fromResult = tool.result ? liveTranscriptsOf(tool.result.text)[0] ?? null : null
    const match = known.get(id) ?? (fromResult ? byPath.get(normalizePath(fromResult)) : undefined) ?? (state === 'running' ? subagents.find((s) => !claimed.has(s.id) && sameLabel(s.label, label)) : undefined)
    if (match) claimed.add(match.id)
    rows.push({ id, label, state, startedAt: match?.startedAt ?? null, activity: last?.text ?? null, transcript: match?.transcriptPath ?? fromResult, result: tool.result?.text ?? null, model: (tool.result ? resultModels(tool.result.text) : null) ?? modelLabel(match?.model, match?.effort) })
  }
  const seen = new Set(rows.map((row) => row.id))
  const paths = new Set(rows.flatMap((row) => (row.transcript ? [normalizePath(row.transcript)] : [])))
  for (const s of subagents) {
    if (seen.has(s.id) || claimed.has(s.id) || (s.transcriptPath && paths.has(normalizePath(s.transcriptPath)))) continue
    rows.push({ id: s.id, label: s.label, state: 'running', transcript: s.transcriptPath, result: null, startedAt: s.startedAt, activity: null, model: modelLabel(s.model, s.effort) })
  }
  return rows
}

/** The sub-agents the tabs show: only those still running (finished ones stay visible in the feed). `blocked` is a finished sub-agent whose result says it was blocked, so it is not kept. */
export const runningSubagentRows = (rows: readonly SubagentRow[]): SubagentRow[] => rows.filter((row) => row.state === 'running')

const normalizePath = (path: string): string => path.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase()

/** Same label, or one is the start of the other (a goal cut at a different length). */
function sameLabel(a: string, b: string): boolean {
  const [x, y] = [a.trim().toLowerCase(), b.trim().toLowerCase()]
  return x !== '' && y !== '' && (x.startsWith(y) || y.startsWith(x))
}

const STATE_LABEL: Record<SubagentState, string> = { running: 'En cours', done: 'Terminé', blocked: 'Bloqué', failed: 'Échec' }
const STATE_TEXT: Record<SubagentState, string> = { running: 'text-accent', done: 'text-ok', blocked: 'text-err', failed: 'text-err' }

function StateIcon({ state, size = 14 }: { state: SubagentState; size?: number }) {
  if (state === 'running') return <span aria-hidden="true" style={{ width: size, height: size }} className="shrink-0 animate-spin rounded-full border-2 border-line-strong border-t-accent" />
  if (state === 'done') return <Icon name="check" size={size} className="shrink-0 text-ok" />
  return <Icon name={state === 'blocked' ? 'alert' : 'x'} size={size} className={`shrink-0 ${STATE_TEXT[state]}`} />
}

const plural = (n: number) => (n > 1 ? 's' : '')

/** `N sous-agents`; the state is the worst one still relevant (running, else blocked/failed, else done). */
export function subagentsSummary(rows: readonly SubagentRow[]): { state: SubagentState; text: string } {
  const has = (state: SubagentState) => rows.some((row) => row.state === state)
  const state: SubagentState = has('running') ? 'running' : has('failed') ? 'failed' : has('blocked') ? 'blocked' : 'done'
  return { state, text: `${rows.length} sous-agent${plural(rows.length)}` }
}

function duration(from: number | null, now: number): string {
  if (from === null || now < from) return ''
  const s = Math.floor((now - from) / 1000)
  return s >= 60 ? `${Math.floor(s / 60)} : ${String(s % 60).padStart(2, '0')}` : `${s} s`
}

const DRAWER = 'mx-auto w-full max-w-[1100px] text-xs'
const DRAWER_HEAD = 'flex min-h-8 w-full items-center gap-2 px-1 text-left text-[13px] text-ink-muted hover:text-ink pointer-coarse:min-h-11'

/** Collapsible `N sous-agents` drawer: a row shows its state, goal, status/duration and last activity; it opens the transcript (or result). */
export interface SubagentControls {
  onSteer?: ((id: string, message: string) => void) | undefined
  onStop?: ((id: string) => void) | undefined
}

/** Steer/Stop of a sub-agent: there is no direct handle, so the instruction goes to the session's active agent as a reply. Only when `live`. */
export function useSubagentControls(sessionId: string, live: boolean): SubagentControls {
  const reply = useApiAction((text: string) => apiPost(routes.sessionReply(sessionId), { text }))
  if (!live) return {}
  return { onSteer: (id, message) => reply.run(`Steer sous-agent ${id} : ${message}`), onStop: (id) => reply.run(`Arrête le sous-agent ${id}.`) }
}

const ROW_BTN = 'rounded-sm border border-line px-1.5 text-[11px] text-ink-muted hover:text-ink pointer-coarse:min-h-11'

function SteerRow({ id, onSteer, onStop }: { id: string } & SubagentControls) {
  const [steering, setSteering] = useState(false)
  const [message, setMessage] = useState('')
  if (steering && onSteer) {
    return (
      <form className="flex items-center gap-1 px-2 pb-1 pl-7" onSubmit={(event) => { event.preventDefault(); if (message.trim() === '') return; onSteer(id, message.trim()); setMessage(''); setSteering(false) }}>
        <input autoFocus value={message} onChange={(event) => setMessage(event.target.value)} placeholder="Consigne…" aria-label="Consigne" className="h-6 min-w-0 flex-1 rounded-sm border border-line bg-canvas px-2 text-xs text-ink" />
        <button type="submit" className={ROW_BTN} disabled={message.trim() === ''}>Envoyer</button>
        <button type="button" className={ROW_BTN} aria-label="Fermer" onClick={() => setSteering(false)}>×</button>
      </form>
    )
  }
  return (
    <div className="flex items-center gap-1 px-2 pb-1 pl-7">
      {onSteer ? <button type="button" className={ROW_BTN} onClick={() => setSteering(true)}>Steer</button> : null}
      {onStop ? <button type="button" className={ROW_BTN} title="Envoie la consigne d'arrêt à l'agent actif de la session, pas au sous-agent directement." onClick={() => onStop(id)}>Stop</button> : null}
    </div>
  )
}

// eslint-disable-next-line react-hooks/purity -- default `now` is the render time
export function SubagentsStatusPanel({ rows, sessionId, now = Date.now(), onSteer, onStop }: { rows: readonly SubagentRow[]; sessionId: string; now?: number } & SubagentControls) {
  const [open, setOpen] = useState(false)
  const [selected, setSelected] = useState<string | null>(null)
  const list = useId()
  if (rows.length === 0) return null
  const summary = subagentsSummary(rows)
  return (
    <section aria-label="Sous-agents" className={DRAWER}>
      <button type="button" className={DRAWER_HEAD} aria-expanded={open} aria-controls={list} onClick={() => setOpen(!open)}>
        <Icon name="chevronDown" size={14} className={`shrink-0 text-ink-faint transition-transform duration-120 ${open ? '' : '-rotate-90'}`} />
        <Icon name="bot" size={14} className="shrink-0" />
        <span className="min-w-0 truncate">{summary.text}</span>
        {summary.state === 'running' ? <span aria-hidden="true" className="size-3 shrink-0 animate-spin rounded-full border-[1.5px] border-line-strong border-t-accent" /> : null}
      </button>
      {open ? (
        <ul id={list} className="max-h-44 space-y-0.5 overflow-auto pb-1">
          {rows.map((row) => (
            <li key={row.id}>
              <button type="button" title={row.label} className="flex w-full items-start gap-2 rounded-sm px-2 py-1 text-left hover:bg-raised pointer-coarse:min-h-11" aria-expanded={selected === row.id} onClick={() => setSelected(selected === row.id ? null : row.id)}>
                <span className="mt-0.5"><StateIcon state={row.state} size={12} /></span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-ink">{row.label || row.id}</span>
                  {row.activity ? <span className="block truncate text-ink-faint">{row.activity}</span> : null}
                </span>
                <span className="flex min-w-0 shrink-0 items-baseline gap-1.5 whitespace-nowrap font-mono text-[11px]">
                  {row.model ? <span title={row.model} className="max-w-[9rem] truncate text-ink-faint">{row.model}</span> : null}
                  <span className={STATE_TEXT[row.state]}>
                    {STATE_LABEL[row.state]}
                    {row.state === 'running' && duration(row.startedAt, now) ? <span className="text-ink-faint"> · {duration(row.startedAt, now)}</span> : null}
                  </span>
                </span>
              </button>
              {row.state === 'running' && (onSteer || onStop) ? <SteerRow id={row.id} onSteer={onSteer} onStop={onStop} /> : null}
              {selected === row.id ? (
                row.transcript ? (
                  <TranscriptView sessionId={sessionId} path={row.transcript} />
                ) : (
                  <pre className="m-0 max-h-48 overflow-auto border-t border-line px-3 py-1.5 break-words whitespace-pre-wrap text-ink">{row.result || 'Pas encore de résultat.'}</pre>
                )
              ) : null}
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  )
}

export interface BackgroundRow {
  id: string
  label: string
}

/** Background work: workflow runs of the activity endpoint plus tools of the feed still awaiting their result (sub-agents excluded). */
export function backgroundRows(lines: readonly StreamLine[], activity: SessionActivity | undefined): BackgroundRow[] {
  const rows: BackgroundRow[] = (activity?.background ?? []).map((run) => ({ id: run.runId, label: run.progress || run.label }))
  for (const line of lines) {
    const tool = line.tool
    if (tool && tool.role !== 'agent' && !tool.result && tool.name !== 'TodoWrite') rows.push({ id: tool.id ?? String(line.id), label: line.text })
  }
  return rows
}

/** Collapsible `N arrière-plan` drawer, one compact line per command. */
export function BackgroundPanel({ rows }: { rows: readonly BackgroundRow[] }) {
  const [open, setOpen] = useState(false)
  const list = useId()
  if (rows.length === 0) return null
  return (
    <section aria-label="Arrière-plan" className={DRAWER}>
      <button type="button" className={DRAWER_HEAD} aria-expanded={open} aria-controls={list} onClick={() => setOpen(!open)}>
        <Icon name="chevronDown" size={14} className={`shrink-0 text-ink-faint transition-transform duration-120 ${open ? '' : '-rotate-90'}`} />
        <Icon name="terminal" size={14} className="shrink-0" />
        <span className="min-w-0 truncate">{rows.length} arrière-plan</span>
      </button>
      {open ? (
        <ul id={list} className="max-h-28 overflow-auto pb-1">
          {rows.map((row) => (
            <li key={row.id} title={row.label} className="flex min-h-7 items-center gap-2 px-2 font-mono text-[12px] text-ink-muted">
              <span aria-hidden="true" className="size-2.5 shrink-0 animate-spin rounded-full border-[1.5px] border-line-strong border-t-accent" />
              <span className="min-w-0 truncate">{row.label}</span>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  )
}
