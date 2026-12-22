import { useId, useMemo, useState, type ReactNode } from 'react'
import { useQuery } from '@tanstack/react-query'
import { routes } from '../../api/actions'
import { apiGet } from '../../api/client'
import type { SessionInfo, StreamLine, ToolCall } from '../../api/types'
import { Icon, type IconName } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'
import { SBTN_ICON } from '../../components/ui/classes'
import { setShowDiffLineNumbers, useUiPrefs } from '../../api/uiPrefs'
import { DiffBody } from '../issue/merge/CodeChanges'
import { liveTranscriptsOf, type StreamState } from '../issue/stream'
import { ChatImage } from './ChatImage'
import { AnsiText, hasAnsi } from './ansi'
import { useCopy } from '../../lib/clipboard'
import { extractToolDiff, generatingImageRatio, inputRows, resultRows, type ToolRow } from './toolView'

const ROLE_BADGE = { skill: { label: 'Skill', tone: 'muted' }, agent: { label: 'Sous-agent', tone: 'accent' } } as const

/** Above these fills the context bar turns amber, then red. */
const CONTEXT_WARN_PERCENT = 60
const CONTEXT_DANGER_PERCENT = 85

/** `62 842` -> `62,8 k`; below a thousand the count itself. */
export function formatTokens(tokens: number): string {
  return tokens < 1000 ? String(tokens) : `${(tokens / 1000).toFixed(1).replace('.', ',').replace(/,0$/, '')} k`
}

/** The context fill as text (`62,8 k / 200 k (31 %)`, or `62,8 k tokens` when the window is unknown) and its percent, null without a window. */
export function contextLabel(context: NonNullable<SessionInfo['context']>): { text: string; percent: number | null } {
  if (!(context.window > 0)) return { text: `${formatTokens(context.tokens)} tokens`, percent: null }
  const percent = Math.min(100, Math.round((context.tokens / context.window) * 100))
  return { text: `${formatTokens(context.tokens)} / ${formatTokens(context.window)} (${percent} %)`, percent }
}

function ContextBar({ percent }: { percent: number }) {
  const tone = percent >= CONTEXT_DANGER_PERCENT ? 'bg-err' : percent >= CONTEXT_WARN_PERCENT ? 'bg-accent' : 'bg-ink-faint'
  return (
    <span role="progressbar" aria-label="Contexte utilisé" aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent} className="h-1.5 w-12 shrink-0 overflow-hidden rounded-xs bg-line">
      <span className={`block h-full ${tone}`} style={{ width: `${percent}%` }} />
    </span>
  )
}

/** An agent id (the provider) in the mono font, 12 px at least. */
export function AgentId({ id }: { id: string }) {
  return <span className="font-mono text-xs leading-4 text-accent uppercase">{id}</span>
}

/**
 * One line under the header: provider, model, effort and context fill; a tap opens the details
 * (what the daemon reports for this provider, the skills and sub-agents seen).
 */
export function AgentInfo({ session, stream }: { session: SessionInfo; stream: Pick<StreamState, 'model' | 'skills' | 'agents'> }) {
  const model = stream.model ?? session.model ?? null
  const context = session.context ? contextLabel(session.context) : null
  const effort = session.effort || null
  const rows: [string, string][] = [
    ['Fournisseur', session.provider || 'claude'],
    ['Modèle', model ? (session.model && session.model !== model ? `${model} (${session.model})` : model) : 'inconnu'],
    ['Effort', effort ?? 'non précisé'],
    ['Contexte', context ? `${context.text}${session.context?.compactions ? `, ${session.context.compactions} compaction(s)` : ''}` : 'non communiqué par ce fournisseur'],
  ]
  return (
    <details className="shrink-0 text-xs text-ink-muted" aria-label="Agent principal">
      <summary className="flex min-h-8 cursor-pointer list-none items-center gap-2 pointer-coarse:min-h-11 font-mono [&::-webkit-details-marker]:hidden">
        <span className="min-w-0 truncate">{[session.provider || 'claude', model, effort].filter(Boolean).join(' · ')}</span>
        {context?.percent != null ? (
          <>
            <ContextBar percent={context.percent} />
            <span className="shrink-0 tabular-nums">{context.text}</span>
          </>
        ) : context ? (
          <span className="shrink-0 tabular-nums">{context.text}</span>
        ) : null}
        <Icon name="chevronDown" size={12} className="ml-auto text-ink-faint" />
      </summary>
      <dl className="mb-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 rounded-sm border border-line bg-card px-3 py-2">
        {rows.map(([name, value]) => (
          <div key={name} className="contents">
            <dt className="text-ink-faint">{name}</dt>
            <dd className="min-w-0 break-words text-ink-soft">{value}</dd>
          </div>
        ))}
        <dt className="text-ink-faint">Skills</dt>
        <dd className="flex min-w-0 flex-wrap gap-1">
          {stream.skills.length > 0 ? stream.skills.map((skill) => <Pill key={skill} tone={ROLE_BADGE.skill.tone}>{skill}</Pill>) : <span className="text-ink-soft">aucun</span>}
        </dd>
        <dt className="text-ink-faint">Sous-agents</dt>
        <dd className="text-ink-soft">{stream.agents}</dd>
      </dl>
    </details>
  )
}

const TOOL_ICONS: [RegExp, IconName][] = [
  [/bash|shell|exec|terminal|command|run/i, 'terminal'],
  [/grep|glob|search|find|list/i, 'search'],
  [/edit|write|patch|replace/i, 'edit'],
  [/read|view|file/i, 'file'],
]

function toolIcon(name: string): IconName {
  return TOOL_ICONS.find(([pattern]) => pattern.test(name))?.[1] ?? 'code'
}

/** What a tool call did: still running, done, or failed. */
type ToolState = 'running' | 'ok' | 'failed'

const stateOf = (tool: ToolCall): ToolState => (tool.result ? (tool.result.isError ? 'failed' : 'ok') : 'running')

const STATE_DOT: Record<ToolState, { cls: string; label: string }> = {
  running: { cls: 'bg-accent animate-pulse', label: 'en cours' },
  ok: { cls: 'bg-ok', label: 'réussi' },
  failed: { cls: 'bg-err', label: 'échec' },
}

function StateDot({ state }: { state: ToolState }) {
  return <span role="img" aria-label={STATE_DOT[state].label} className={`size-1.5 shrink-0 rounded-full ${STATE_DOT[state].cls}`} />
}

/** The target of a tool line: what follows `Name · ` in its summary. */
function targetOf(line: StreamLine, tool: ToolCall): string {
  if (tool.role !== 'tool') return tool.label || tool.name
  const prefix = `${tool.name} · `
  return line.text.startsWith(prefix) ? line.text.slice(prefix.length) : ''
}

const ROW_TONE = { ok: 'text-ok', err: 'text-err' } as const

/** `label → value` lines: a code value in a mono block, a long text wrapped. */
function Rows({ rows, error }: { rows: ToolRow[]; error?: boolean }) {
  return (
    <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1 px-3 py-1.5">
      {rows.map((row, index) => (
        <div key={index} className="col-span-2 grid grid-cols-subgrid items-baseline">
          <dt className="text-ink-faint empty:hidden">{row.label}</dt>
          <dd className={`m-0 min-w-0 break-words [overflow-wrap:anywhere] whitespace-pre-wrap ${row.label ? '' : 'col-span-2'} ${row.code ? 'rounded-sm bg-raised px-2 py-1 text-ink' : 'font-sans text-sm leading-5'} ${row.tone ? ROW_TONE[row.tone] : error ? 'text-err' : 'text-ink'}`}>{row.code && hasAnsi(row.text) ? <AnsiText text={row.text} /> : row.text}</dd>
        </div>
      ))}
    </dl>
  )
}

const MINI_BTN = 'rounded-sm border border-line px-1.5 py-0.5 text-xs hover:bg-raised pointer-coarse:min-h-11'

/** `+N -M` of an edit tool, nothing when it changed no line. */
function DiffBadge({ additions, deletions }: { additions: number; deletions: number }) {
  if (additions + deletions === 0) return null
  return (
    <span className="shrink-0 tabular-nums" title="Lignes ajoutées / supprimées">
      <span className="text-ok">+{additions}</span> <span className="text-err">-{deletions}</span>
    </span>
  )
}

/** The input then the result of a call, as readable rows (or the raw text), its diff when it edits, copy and « Afficher tout ». */
function ToolPanel({ id, tool, sessionId, images }: { id: string; tool: ToolCall; sessionId?: string | undefined; images?: readonly string[] | undefined }) {
  const [raw, setRaw] = useState(false)
  const [expanded, setExpanded] = useState(false)
  const [diffShown, setDiffShown] = useState(false)
  const { copied, copy } = useCopy()
  const prefs = useUiPrefs()
  const diff = useMemo(() => extractToolDiff(tool), [tool])
  const input = tool.input === undefined ? [{ label: '', text: tool.inputText, code: true }] : inputRows(tool.input, { expanded, omitDiffKeys: diff !== null })
  const resultText = tool.result ? (expanded ? (tool.result.rawText ?? tool.result.text) : tool.result.text) || '(vide)' : ''
  const results = tool.result ? resultRows(resultText, expanded) : []
  const rawInput = tool.input === undefined ? tool.inputText : JSON.stringify(tool.input, null, 2)
  const rawBody = `${rawInput}${tool.result ? `\n\n${tool.result.rawText ?? tool.result.text}` : ''}`
  const cut = tool.result?.rawText !== undefined || [...input, ...results].some((row) => row.truncated)
  return (
    <div id={id} className="my-0.5 ml-5 max-h-72 overflow-auto rounded-sm border border-line bg-card font-mono text-xs leading-[18px] @max-md/chat:ml-0 @max-md/chat:max-h-[60vh]">
      <div className="flex items-center gap-1 border-b border-line px-2 py-1">
        <div role="group" aria-label="Affichage" className="flex gap-1">
          {([false, true] as const).map((value) => (
            <button key={String(value)} type="button" aria-pressed={raw === value} className={`${MINI_BTN} ${raw === value ? 'text-accent' : 'text-ink-muted'}`} onClick={() => setRaw(value)}>
              {value ? 'Brut' : 'Formaté'}
            </button>
          ))}
        </div>
        <button type="button" className={`${MINI_BTN} ml-auto text-ink-muted`} onClick={() => copy(rawBody)}>
          {copied ? 'Copié' : 'Copier'}
        </button>
      </div>
      {raw ? (
        <pre className="m-0 px-3 py-1.5 break-words [overflow-wrap:anywhere] whitespace-pre-wrap text-ink">{hasAnsi(rawBody) ? <AnsiText text={rawBody} /> : rawBody}</pre>
      ) : (
        <>
          <Rows rows={input} />
          {diff ? (
            prefs.hideCodeDiffs && !diffShown ? (
              <p className="m-0 flex items-center gap-2 border-t border-line px-3 py-1.5 text-ink-faint">
                Diff masqué
                <button type="button" className={MINI_BTN} onClick={() => setDiffShown(true)}>
                  Afficher
                </button>
              </p>
            ) : (
              <div>
                <div className="flex justify-end border-t border-line px-2 pt-1">
                  <button type="button" aria-pressed={prefs.showDiffLineNumbers} aria-label="Numéros de ligne" title="Numéros de ligne" className={`${MINI_BTN} ${prefs.showDiffLineNumbers ? 'text-accent' : 'text-ink-faint'}`} onClick={() => setShowDiffLineNumbers(!prefs.showDiffLineNumbers)}>
                    #
                  </button>
                </div>
                <DiffBody patch={diff.patch} showLineNumbers={prefs.showDiffLineNumbers} />
              </div>
            )
          ) : null}
          {tool.result ? (
            <div className="border-t border-line">
              <Rows rows={results} error={tool.result.isError} />
            </div>
          ) : (
            <p className="border-t border-line px-3 py-1.5 text-ink-faint">Pas de résultat pour l'instant.</p>
          )}
          {cut && !expanded ? (
            <div className="border-t border-line px-3 py-1.5">
              <button type="button" className={MINI_BTN} onClick={() => setExpanded(true)}>
                Afficher tout
              </button>
            </div>
          ) : null}
        </>
      )}
      {sessionId && images?.length ? (
        <div className="flex flex-wrap gap-1.5 border-t border-line p-2">
          {images.map((path) => (
            <ChatImage key={path} sessionId={sessionId} path={path} />
          ))}
        </div>
      ) : null}
    </div>
  )
}

/** A sober skeleton at the ratio of the image being generated (at most 280 px wide or tall). */
function GeneratingImage({ ratio }: { ratio: number }) {
  const side = ratio >= 1 ? { width: 280, aspectRatio: ratio } : { height: 280, aspectRatio: ratio }
  return (
    <div className="my-1 ml-5 @max-md/chat:ml-0">
      <div data-testid="image-skeleton" className="animate-pulse rounded-card border border-line bg-raised" style={{ ...side, maxWidth: '100%' }} />
      <p className="mt-1 text-xs text-ink-faint">Génération d'image…</p>
    </div>
  )
}

const ROW = 'flex h-7 w-full items-center gap-2 rounded-sm px-2 text-left font-mono text-xs leading-4 hover:bg-raised pointer-coarse:h-11'

/** A tool call: one 28 px line (verb, target, state); Enter or a click shows the input and the result; folded by default, even on failure (the status dot and colour flag it). */
export function ToolLine({ line, tool, sessionId, images }: { line: StreamLine; tool: ToolCall; sessionId?: string | undefined; images?: readonly string[] | undefined }) {
  const [asked, setAsked] = useState<boolean | null>(null)
  const panel = useId()
  const state = stateOf(tool)
  const open = asked ?? false
  const diff = useMemo(() => extractToolDiff(tool), [tool])
  const ratio = generatingImageRatio(tool)
  return (
    <li data-tool className={line.parent ? 'ml-3.5 border-l border-line pl-4 @max-md/chat:ml-1.5 @max-md/chat:pl-2' : undefined}>
      <button type="button" title={`${tool.name} ${targetOf(line, tool)}`.trim()} className={`${ROW} ${state === 'failed' ? 'text-err bg-err/8 border-b border-err/40' : 'text-ink'}`} aria-expanded={open} aria-controls={panel} onClick={() => setAsked(!open)}>
        <Icon name="chevronRight" size={12} className={`text-ink-faint transition-transform duration-120 ${open ? 'rotate-90' : ''}`} />
        <Icon name={toolIcon(tool.name)} size={14} />
        {/* On a narrow conversation the icon says which tool it is: the name stays for screen readers and in the tooltip. */}
        <span className={`shrink-0 @max-md/chat:sr-only ${state === 'failed' ? '' : 'text-ink-muted'}`}>{tool.name}</span>
        <span className="min-w-0 flex-1 truncate">{targetOf(line, tool)}</span>
        {diff ? <DiffBadge additions={diff.additions} deletions={diff.deletions} /> : null}
        {images?.length ? <span className="shrink-0 text-ink-faint">{images.length} img</span> : null}
        <StateDot state={state} />
      </button>
      {ratio !== null ? <GeneratingImage ratio={ratio} /> : null}
      {open ? <ToolPanel id={panel} tool={tool} sessionId={sessionId} images={images} /> : null}
    </li>
  )
}

/** Consecutive plain tool calls: one folded line (`4 appels outils`) that opens on the calls; folded by default. */
export function ToolGroup({ lines, sessionId, toolImages }: { lines: { line: StreamLine; tool: ToolCall }[]; sessionId?: string | undefined; toolImages?: ReadonlyMap<string, string[]> | undefined }) {
  const [asked, setAsked] = useState<boolean | null>(null)
  const body = useId()
  const failed = lines.filter(({ tool }) => stateOf(tool) === 'failed').length
  const running = lines.filter(({ tool }) => stateOf(tool) === 'running').length
  const open = asked ?? false
  const sum = lines.reduce((acc, { tool }) => {
    const diff = extractToolDiff(tool)
    return { additions: acc.additions + (diff?.additions ?? 0), deletions: acc.deletions + (diff?.deletions ?? 0) }
  }, { additions: 0, deletions: 0 })
  return (
    <li data-tool>
      <button type="button" className={`${ROW} text-ink-muted`} aria-expanded={open} aria-controls={body} onClick={() => setAsked(!open)}>
        <Icon name="chevronRight" size={12} className={`text-ink-faint transition-transform duration-120 ${open ? 'rotate-90' : ''}`} />
        <span>{lines.length} appels outils</span>
        <span className="ml-auto" />
        <DiffBadge additions={sum.additions} deletions={sum.deletions} />
        <span className={`shrink-0 tabular-nums ${failed > 0 ? 'text-err' : 'text-ink-faint'}`}>
          {failed > 0 ? `${failed} ${failed > 1 ? 'échecs' : 'échec'}` : running > 0 ? `${running} en cours` : ''}
        </span>
      </button>
      {open ? (
        <ul id={body} className="ml-2 flex flex-col gap-0.5 border-l border-line pl-2">
          {lines.map(({ line, tool }) => (
            <ToolLine key={line.id} line={line} tool={tool} sessionId={sessionId} images={tool.id ? toolImages?.get(tool.id) : undefined} />
          ))}
        </ul>
      ) : null}
    </li>
  )
}

/** A Hermes sub-agent's live transcript file, fetched when opened; the button reloads it. */
export function TranscriptView({ sessionId, path }: { sessionId: string; path: string }) {
  const transcript = useQuery({ queryKey: ['subagent-transcript', sessionId, path], queryFn: () => apiGet<{ text: string }>(routes.subagentTranscript(sessionId, path)) })
  return (
    <div className="border-t border-line">
      <div className="flex items-center gap-2 px-3 py-1 text-ink-faint">
        <span className="min-w-0 flex-1 truncate" title={path}>Transcript · {path}</span>
        <button type="button" className="rounded-sm border border-line px-1.5 hover:bg-raised" onClick={() => void transcript.refetch()} disabled={transcript.isFetching}>
          Rafraîchir
        </button>
      </div>
      <pre className="m-0 max-h-72 overflow-auto px-3 py-1.5 break-words whitespace-pre-wrap text-ink">{transcript.isError ? 'Transcript introuvable.' : transcript.data ? transcript.data.text || '(vide)' : 'Chargement…'}</pre>
    </div>
  )
}

/** A sub-agent the main agent started: one 36 px line (state, id, task, model, effort); opened, its input, its own conversation (`children`), its Hermes transcripts and its result. */
export function SubAgentLine({ line, tool, agent, sessionId, children }: { line: StreamLine; tool: ToolCall; agent: string; sessionId?: string; children?: ReactNode }) {
  const [open, setOpen] = useState(false)
  const panel = useId()
  const state = stateOf(tool)
  const transcripts = tool.result ? liveTranscriptsOf(tool.result.text) : []
  return (
    <li data-tool>
      {/* Narrow conversation: state, agent and tool on the first row, then the whole task, then model and effort. */}
      <div className="flex min-h-9 flex-wrap items-center gap-x-2 gap-y-0.5 rounded-sm border border-line bg-card px-2 @max-md/chat:py-1">
        {state === 'running' ? <span role="img" aria-label="en cours" className="size-3 shrink-0 animate-spin rounded-full border-[1.5px] border-line-strong border-t-accent" /> : <StateDot state={state} />}
        <AgentId id={agent} />
        <span className="shrink-0 font-mono text-[11px] text-ink-faint">{tool.name}</span>
        <span className="min-w-0 flex-1 truncate text-[13px] leading-5 @max-md/chat:order-1 @max-md/chat:line-clamp-2 @max-md/chat:basis-full @max-md/chat:pl-5 @max-md/chat:whitespace-normal">{targetOf(line, tool)}</span>
        {(['model', 'effort'] as const).some((field) => typeof (tool.input as Record<string, unknown> | null | undefined)?.[field] === 'string') ? (
          <span className="flex shrink-0 gap-1 @max-md/chat:order-2 @max-md/chat:basis-full @max-md/chat:pb-1 @max-md/chat:pl-5">
            {(['model', 'effort'] as const).map((field) => {
              const value = (tool.input as Record<string, unknown> | null | undefined)?.[field]
              return typeof value === 'string' && value ? (
                <span key={field} className="shrink-0 rounded-xs border border-line px-1 font-mono text-[11px] text-ink-muted" title={field === 'model' ? 'Modèle du sous-agent' : 'Effort du sous-agent'}>
                  {value}
                </span>
              ) : null
            })}
          </span>
        ) : null}
        <button type="button" className={`${SBTN_ICON} h-7 w-7 pointer-coarse:h-11 @max-md/chat:ml-auto`} aria-expanded={open} aria-controls={panel} aria-label={open ? 'Replier le détail du sous-agent' : 'Déplier le détail du sous-agent'} onClick={() => setOpen(!open)}>
          <Icon name="chevronDown" size={16} className={`transition-transform duration-120 ${open ? 'rotate-180' : ''}`} />
        </button>
      </div>
      {open ? (
        <div id={panel}>
          <ToolPanel id={`${panel}-tool`} tool={tool} />
          {children ? <ul className="my-1 ml-5 flex flex-col gap-1 border-l border-line pl-3 @max-md/chat:ml-1.5 @max-md/chat:pl-2">{children}</ul> : null}
          {sessionId ? transcripts.map((path) => <TranscriptView key={path} sessionId={sessionId} path={path} />) : null}
        </div>
      ) : null}
    </li>
  )
}
