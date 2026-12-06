import { useState } from 'react'
import type { SessionInfo, StreamLine, ToolCall } from '../../api/types'
import { Icon } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'
import type { StreamState } from '../issue/stream'

const ROLE_BADGE = { skill: { label: 'Skill', tone: 'violet' }, agent: { label: 'Sous-agent', tone: 'accent' } } as const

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
  const tone = percent >= CONTEXT_DANGER_PERCENT ? 'bg-red-500' : percent >= CONTEXT_WARN_PERCENT ? 'bg-amber-400' : 'bg-accent'
  return (
    <span role="progressbar" aria-label="Contexte utilisé" aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent} className="h-1.5 w-12 shrink-0 overflow-hidden rounded-full bg-line">
      <span className={`block h-full ${tone}`} style={{ width: `${percent}%` }} />
    </span>
  )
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
      <summary className="flex min-h-9 cursor-pointer list-none items-center gap-2 [&::-webkit-details-marker]:hidden">
        <span className="min-w-0 truncate">{[session.provider || 'claude', model, effort].filter(Boolean).join(' · ')}</span>
        {context?.percent != null ? (
          <>
            <ContextBar percent={context.percent} />
            <span className="shrink-0">{context.percent} %</span>
          </>
        ) : null}
        <Icon name="chevronDown" size={12} className="ml-auto text-ink-faint" />
      </summary>
      <dl className="mb-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 rounded-card border border-line bg-card px-3 py-2">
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

/** A tool call: one compact line (icon, name, short summary); a tap shows the input and the result. Skills and sub-agents carry a badge. */
export function ToolLine({ line, tool }: { line: StreamLine; tool: ToolCall }) {
  const [open, setOpen] = useState(false)
  const badge = tool.role === 'tool' ? null : ROLE_BADGE[tool.role]
  return (
    <li className={line.parent ? 'ml-4 border-l border-line pl-2' : undefined}>
      <details onToggle={(event) => setOpen(event.currentTarget.open)}>
        <summary className="flex min-h-7 cursor-pointer list-none items-center gap-1.5 font-mono text-xs text-accent [&::-webkit-details-marker]:hidden">
          <Icon name={open ? 'chevronDown' : 'chevronRight'} size={12} className="text-ink-faint" />
          {badge ? <Pill tone={badge.tone}>{badge.label}</Pill> : null}
          <span className="min-w-0 flex-1 truncate">{badge ? tool.label || tool.name : line.text}</span>
          {tool.result?.isError ? <Pill tone="danger">erreur</Pill> : null}
        </summary>
        {open ? (
          <div className="mb-1 space-y-1 text-xs">
            <p className="font-mono text-ink-faint">{tool.name}</p>
            <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-card border border-line bg-card px-2 py-1 font-mono text-ink-soft">{tool.inputText}</pre>
            {tool.result ? (
              <pre className={`max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-card border px-2 py-1 font-mono ${tool.result.isError ? 'border-red-900/60 text-red-300' : 'border-line text-ink-soft'}`}>{tool.result.text || '(vide)'}</pre>
            ) : (
              <p className="text-ink-faint">Pas de résultat pour l'instant.</p>
            )}
          </div>
        ) : null}
      </details>
    </li>
  )
}
