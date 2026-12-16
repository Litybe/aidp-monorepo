import { Link } from '@tanstack/react-router'
import { memo, useEffect, useState } from 'react'
import { apiPost, routes, useApiAction } from '../../api/actions'
import { recordFlowToggle, toggleFlow } from '../../api/flowUndo'
import { useTicketCosts } from '../../api/f1queries'
import type { QueueEntry, Ticket, TicketCost } from '../../api/types'
import { ActionButton, FeedbackLine } from '../../components/ActionControls'
import { StatusIcon } from '../../components/StatusIcon'
import { LaunchRunButton } from '../../components/run/LaunchButtons'
import type { Tone } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'
import { elapsedLabel, formatTokens, formatUsd } from '../../lib/format'
import { registerContextActions } from '../../lib/contextActions'
import { useTicker } from '../../realtime/context'
import { blockedReason, canSendToTest, columnOf, displayTitle, isBug, routeOf, ticketNumber } from './columns'
import { DRAG_TYPE } from './dropMove'
import { BugBadge } from './BugBadge'
import { BlockedByBadge } from './BlockedByBadge'
import { openBlockerCount } from './ticketLinks'
import { RecoveryButtons, factsOfSummary } from '../issue/Unblock'
import { ComplexitySelect } from './ComplexitySelect'
import { RouteBadge } from './RouteBadge'
import { ticketIconStatus } from './ticketStatus'

export const ACTIVE_FLOW = new Set(['running', 'pausing', 'waiting_human', 'waiting_external'])

/** Short label and tone of a flow status worth showing on a card; null for the quiet ones. */
export const FLOW_PILL: Record<string, { label: string; tone: Tone }> = {
  running: { label: 'en cours', tone: 'accent' },
  pausing: { label: 'mise en pause', tone: 'muted' },
  paused: { label: 'en pause', tone: 'muted' },
  waiting_human: { label: 'décision attendue', tone: 'warn' },
  waiting_external: { label: 'attend un hôte', tone: 'muted' },
  failed: { label: 'échec', tone: 'danger' },
  escalated: { label: 'escaladé', tone: 'danger' },
  aborted: { label: 'interrompu', tone: 'danger' },
}

/** The pill of a flow: a running step whose agent asked a question waits for the owner's answer. */
export function flowPillOf(status: string, stepReason?: string | null): { label: string; tone: Tone } | undefined {
  if (status === 'running' && stepReason === 'agent-question') return { label: 'attend ta réponse', tone: 'warn' }
  return FLOW_PILL[status]
}

/** Elapsed time of the running flow; the label changes once a minute, so the card re-renders as rarely. */
export function ElapsedLabel({ startedAt }: { startedAt: string }) {
  const label = useTicker((now) => elapsedLabel(startedAt, null, now))
  return <span>{label}</span>
}

export function costLabel(cost: TicketCost | undefined): string {
  if (!cost) return ''
  const tokens = cost.totals?.totalTokens ?? cost.totalTokens ?? cost.tokens
  if (typeof cost.costUsd === 'number' && cost.costUsd > 0) {
    return typeof tokens === 'number' && tokens > 0 ? `${formatUsd(cost.costUsd)} · ${formatTokens(tokens)}` : formatUsd(cost.costUsd)
  }
  return typeof tokens === 'number' && tokens > 0 ? formatTokens(tokens) : ''
}

function CostChip({ ticketKey }: { ticketKey: string }) {
  const cost = useTicketCosts(ticketKey)
  const label = costLabel(cost)
  return label ? (
    <span className="flex items-center gap-1" title="Coût">
      <Icon name="budget" size={12} className="text-ink-faint" />
      {label}
    </span>
  ) : null
}

/** Review and test rounds: from the cost route when it says, else the flow iteration. */
function turnsLabel(ticket: Ticket, cost: TicketCost | undefined): string {
  const parts: string[] = []
  const review = cost?.reviewTurns
  const test = cost?.testTurns
  if (typeof review === 'number') parts.push(`revue ${review}`)
  if (typeof test === 'number') parts.push(`test ${test}`)
  if (parts.length === 0 && typeof cost?.turns === 'number') parts.push(`${cost.turns} tours`)
  if (parts.length === 0 && (ticket.flowSummary?.iteration ?? 0) > 1) parts.push(`tour ${ticket.flowSummary?.iteration}`)
  return parts.join(' · ')
}

interface CardProps {
  ticket: Ticket
  queue: readonly QueueEntry[]
  selected?: boolean | undefined
  onSelect?: ((ticket: Ticket) => void) | undefined
}

function TurnsChip({ ticket }: { ticket: Ticket }) {
  const cost = useTicketCosts(ticket.key)
  const label = turnsLabel(ticket, cost)
  return label ? <span title="Tours de revue et de test">{label}</span> : null
}

export function CardActions({ ticket, queue }: CardProps) {
  const column = columnOf(ticket)
  const flow = ticket.flowSummary ?? null
  const flowActive = flow !== null && ACTIVE_FLOW.has(flow.status)
  const queued = queue.find((entry) => entry.target === ticket.key)
  const post = useApiAction((request: { path: string; body?: unknown }) => apiPost(request.path, request.body))
  const send = (path: string, body?: unknown, onSuccess?: () => void) => () =>
    post.run(body === undefined ? { path } : { path, body }, onSuccess ? { onSuccess } : undefined)

  const toTest = useApiAction(() =>
    apiPost(routes.ticketStatus(ticket.key), { status: ticket.status, phase: 'to-test', reason: 'envoyée en test depuis le front' }),
  )

  return (
    <div className="mt-2.5 flex flex-wrap items-center gap-1.5 border-t border-line pt-2.5">
      {canSendToTest(ticket) && !toTest.feedback.soon ? (
        <ActionButton label="Envoyer en test" tone="primary" icon="unity" onRun={() => toTest.run()} />
      ) : null}
      {column === 'triage' || column === 'blocked' ? (
        <ActionButton
          label="Rendre prête"
          tone="primary"
          icon="check"
          onRun={send(routes.ticketStatus(ticket.key), { status: 'todo', reason: 'rendue prête depuis le front' })}
        />
      ) : null}
      {column === 'ready' || column === 'queued' ? (
        <ActionButton label="Lancer maintenant" tone="primary" icon="play" onRun={send(routes.ticketStart(ticket.key), {})} />
      ) : null}
      {!flowActive ? <LaunchRunButton ticket={ticket} /> : null}
      {column === 'queued' ? (
        <ActionButton
          label="Monter en priorité"
          icon="arrowUp"
          onRun={queued ? send(routes.queuePromote(queued.id)) : send(routes.ticketStart(ticket.key), {})}
        />
      ) : null}
      {flowActive && flow ? <ActionButton label="Pause du flow" icon="pause" onRun={send(routes.flowPause(flow.flowKey), undefined, () => recordFlowToggle(flow.flowKey, true))} /> : null}
      {flow?.status === 'paused' || flow?.status === 'pausing' ? (
        <ActionButton label="Reprendre le flow" tone="primary" icon="play" onRun={send(routes.flowResume(flow.flowKey), undefined, () => recordFlowToggle(flow.flowKey, false))} />
      ) : null}
      {flowActive && flow?.stepId ? (
        <ActionButton
          label="Skip l'étape"
          confirm={`Passer l'étape ${flow.stepId} ?`}
          onRun={send(routes.step(flow.flowKey, flow.stepId, 'skip'))}
        />
      ) : null}
      {flow && flow.stepId && (flow.status === 'failed' || flow.status === 'escalated') ? (
        <ActionButton label="Relancer l'étape" tone="primary" icon="refresh" onRun={send(routes.step(flow.flowKey, flow.stepId, 'retry'))} />
      ) : null}
      <RecoveryButtons ticket={ticket} flow={factsOfSummary(ticket)} stuck={false} />
      <ActionButton
        label="Annuler"
        tone="danger"
        confirm={`Annuler ${ticketNumber(ticket)} ?`}
        onRun={send(routes.ticketCancel(ticket.key), {})}
      />
      <FeedbackLine feedback={post.feedback} />
      <FeedbackLine feedback={toTest.feedback} />
    </div>
  )
}

export const TicketCard = memo(function TicketCard({ ticket, queue, selected = false, onSelect }: CardProps) {
  const [open, setOpen] = useState(false)
  const [dragging, setDragging] = useState(false)
  const flow = ticket.flowSummary ?? null
  const reason = columnOf(ticket) === 'blocked' ? blockedReason(ticket) : null
  const step = flow?.stepId ?? flow?.phase ?? null
  const pill = flow ? flowPillOf(flow.status, flow.stepReason) : undefined
  const live = flow?.startedAt && ACTIVE_FLOW.has(flow.status)
  const bug = isBug(ticket)
  const blockedCount = openBlockerCount(ticket)
  const flowKey = flow?.flowKey
  const flowStatus = flow?.status
  useEffect(() => {
    if (!flowKey || !flowStatus) return
    return registerContextActions(ticket.key, () =>
      ACTIVE_FLOW.has(flowStatus)
        ? [{ label: 'Pause du flow', run: () => void toggleFlow(flowKey, true) }]
        : flowStatus === 'paused' || flowStatus === 'pausing'
          ? [{ label: 'Reprendre le flow', run: () => void toggleFlow(flowKey, false) }]
          : [],
    )
  }, [ticket.key, flowKey, flowStatus])
  return (
    <article
      className={`group cursor-grab rounded-[3px] border bg-canvas px-2 py-1.5 transition-colors hover:border-line-strong hover:bg-card active:cursor-grabbing ${dragging ? 'opacity-50' : ''} ${selected ? 'border-accent bg-card' : open ? 'border-line-strong' : 'border-line'}`}
      draggable
      onDragStart={(event) => {
        event.dataTransfer.setData(DRAG_TYPE, ticket.key)
        event.dataTransfer.effectAllowed = 'move'
        setDragging(true)
      }}
      onDragEnd={() => setDragging(false)}
      data-testid={`card-${ticket.key}`}
      data-ctx-id={ticket.key}
      data-ctx-title={displayTitle(ticket.summary)}
      data-bug={bug ? 'true' : undefined}
      aria-selected={selected ? 'true' : undefined}
    >
      <header className="flex items-start gap-1.5">
        <StatusIcon status={ticketIconStatus(ticket)} size={12} className="mt-[3px]" />
        {onSelect ? (
          <button
            type="button"
            onClick={() => onSelect(ticket)}
            className="line-clamp-2 min-w-0 flex-1 text-left text-[13px] leading-[1.3] text-ink hover:text-accent"
            title={ticket.summary}
          >
            <span className="mr-1.5 font-mono text-xs text-ink-muted">{ticketNumber(ticket)}</span>
            {displayTitle(ticket.summary)}
          </button>
        ) : (
          <Link
            to="/issue/$key"
            params={{ key: ticket.key }}
            className="line-clamp-2 min-w-0 flex-1 text-[13px] leading-[1.3] text-ink hover:text-accent"
            title={ticket.summary}
          >
            <span className="mr-1.5 font-mono text-xs text-ink-muted">{ticketNumber(ticket)}</span>
            {displayTitle(ticket.summary)}
          </Link>
        )}
        <RouteBadge route={routeOf(ticket)} />
        {bug ? <BugBadge /> : null}
        <button
          type="button"
          className={`-mr-0.5 ml-0.5 flex size-5 shrink-0 items-center justify-center rounded-sm text-ink-faint hover:bg-raised hover:text-ink ${open ? 'bg-raised text-ink' : 'opacity-60 group-hover:opacity-100'}`}
          aria-expanded={open}
          aria-label={`Actions ${ticketNumber(ticket)}`}
          onClick={() => setOpen((value) => !value)}
        >
          <Icon name="dots" size={14} />
        </button>
      </header>
      <div className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 pl-[18px] font-mono text-[10.5px] text-ink-faint">
        {blockedCount > 0 ? <BlockedByBadge count={blockedCount} /> : null}
        {reason ? (
          <Pill tone="warn">{reason}</Pill>
        ) : pill ? (
          <Pill tone={pill.tone} dot>
            {pill.label}
          </Pill>
        ) : null}
        {step ? <span className="text-ink-muted">{step}</span> : ticket.priority ? <span>{ticket.priority}</span> : null}
        {live && flow.startedAt ? <ElapsedLabel startedAt={flow.startedAt} /> : null}
        <CostChip ticketKey={ticket.key} />
        <TurnsChip ticket={ticket} />
        <ComplexitySelect ticket={ticket} />
      </div>
      {open ? <CardActions ticket={ticket} queue={queue} /> : null}
    </article>
  )
})
