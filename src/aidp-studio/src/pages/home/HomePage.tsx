import { Link } from '@tanstack/react-router'
import { memo, useMemo } from 'react'
import { apiPost, gateDecision, routes, stepChoices, useApiAction } from '../../api/actions'
import { useFlow, useInbox, useTicketCostMap, useTickets, type TicketCosts } from '../../api/f1queries'
import { useDispatcherBudget, useDispatcherPaused, useLastRateLimit, useSubscriptionQuotas } from '../../api/queries'
import type { DispatcherBudget, FlowDecision, InboxEntry, Ticket } from '../../api/types'
import type { UnityStatus } from '../../api/types/unity'
import { ActionButton, FeedbackLine } from '../../components/ActionControls'
import { Async } from '../../components/Async'
import { StatusDot } from '../../components/StatusDot'
import { StatusIcon } from '../../components/StatusIcon'
import { BUTTON, TOUCH_LINK } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { PageHeader } from '../../components/ui/PageHeader'
import { formatDateTime, formatUsd } from '../../lib/format'
import { computeGauge, gaugeInputs, resetLabel, RESET_PASSED, type GaugeLevel } from '../../lib/gauge'
import { resetIn } from '../../lib/quotas'
import { useTicker } from '../../realtime/context'
import { blockedReason, displayTitle, ticketNumber } from '../board/columns'
import { costLabel, ElapsedLabel } from '../board/TicketCard'
import { groupInbox, inboxTotal } from '../inbox/groups'
import { keyOf, QuestionItem } from '../inbox/items'
import { ticketLabel, useUnityStatus } from '../unity/queries'
import { summarize } from './summary'

const NO_TICKETS: never[] = []
const NO_ENTRIES: never[] = []
const ALL_COSTS = (costs: TicketCosts) => costs
const selectBudget = (budget: DispatcherBudget) => budget
/** Inbox rows shown on the home page before « Voir l'inbox ». */
export const HOME_INBOX_MAX = 5
const QUEUE_MAX = 8

function SectionHeader({ title, count, right }: { title: string; count?: number; right?: React.ReactNode }) {
  return (
    <header className="flex items-baseline gap-2 border-b border-line pb-1.5">
      <h2 className="text-[13.5px] font-semibold text-ink">{title}</h2>
      {count !== undefined ? <span className="font-pixel text-xs font-medium text-ink-faint tabular-nums">{count}</span> : null}
      {right ? <span className="ml-auto text-xs text-ink-faint">{right}</span> : null}
    </header>
  )
}

const ActiveRow = memo(function ActiveRow({ ticket, cost }: { ticket: Ticket; cost: string }) {
  const flow = ticket.flowSummary
  const pause = useApiAction(() => (flow ? apiPost(routes.flowPause(flow.flowKey)) : Promise.resolve()))
  if (!flow) return null
  const waiting = flow.status === 'waiting_human'
  const stepLabel = waiting ? 'décision attendue' : flow.stepId ?? flow.phase ?? flow.status
  return (
    <li className="flex flex-col">
      <div className="flex h-[38px] pointer-coarse:h-11 items-center gap-3 rounded-sm px-2 hover:bg-card">
        <StatusIcon status={waiting ? 'human' : 'running'} size={12} />
        <span className="w-12 shrink-0 font-mono text-xs text-ink-muted">{ticketNumber(ticket)}</span>
        <Link to="/issue/$key" params={{ key: ticket.key }} className="min-w-0 flex-1 truncate text-ink hover:text-accent pointer-coarse:py-3">
          {displayTitle(ticket.summary)}
        </Link>
        <span className="hidden max-w-40 truncate text-xs text-ink-muted sm:inline">{stepLabel}</span>
        {flow.startedAt ? (
          <span className="w-14 shrink-0 text-right font-mono text-xs text-ink-muted tabular-nums">
            <ElapsedLabel startedAt={flow.startedAt} />
          </span>
        ) : null}
        {cost ? <span className="hidden shrink-0 whitespace-nowrap text-right font-mono text-xs text-ink tabular-nums md:inline">{cost}</span> : null}
        {flow.status === 'running' ? <ActionButton label="Pause du flow" onRun={() => pause.run()} /> : null}
      </div>
      <FeedbackLine feedback={pause.feedback} />
    </li>
  )
})

function DecisionRow({ decision, approve, reject }: { decision: FlowDecision; approve: string; reject?: string }) {
  const inbox = useFlow(decision.key).data?.inbox
  const choices = stepChoices(inbox, decision.stepId)
  const post = useApiAction((verb: 'approve' | 'reject') => {
    const request = gateDecision(decision.key, decision.stepId, verb === 'approve', choices)
    return apiPost(request.path, request.body)
  })
  return (
    <li className="flex flex-col">
      <div className="flex min-h-[38px] items-center gap-3 rounded-sm px-2 hover:bg-card">
        <StatusIcon status="success" size={12} />
        <span className="w-12 shrink-0 font-mono text-xs text-ink-muted">{decision.key}</span>
        <Link to="/issue/$key" params={{ key: decision.key }} className="min-w-0 flex-1 truncate text-ink hover:text-accent pointer-coarse:py-3">
          {decision.entry.title}
        </Link>
        <span className="hidden truncate font-mono text-xs text-ink-faint sm:inline">{decision.stepId}</span>
        <span className="flex shrink-0 items-center gap-1.5">
          <ActionButton label={approve} tone="primary" onRun={() => post.run('approve')} />
          {reject ? <ActionButton label={reject} tone="danger" confirm={`${reject} ${decision.key} ?`} onRun={() => post.run('reject')} /> : null}
        </span>
      </div>
      <FeedbackLine feedback={post.feedback} />
    </li>
  )
}

function BlockedRow({ ticket }: { ticket: Ticket }) {
  const post = useApiAction(() =>
    apiPost(routes.ticketStatus(ticket.key), { status: 'todo', reason: 'débloquée depuis l’Accueil' }),
  )
  const reason = blockedReason(ticket)
  return (
    <li className="flex flex-col">
      <div className="flex min-h-[38px] items-center gap-3 rounded-sm px-2 hover:bg-card">
        <StatusIcon status="failure" size={12} />
        <span className="w-12 shrink-0 font-mono text-xs text-ink-muted">{ticketNumber(ticket)}</span>
        <Link to="/issue/$key" params={{ key: ticket.key }} className="min-w-0 flex-1 truncate text-ink hover:text-accent pointer-coarse:py-3">
          {displayTitle(ticket.summary)}
        </Link>
        {reason ? <span className="hidden max-w-44 truncate text-xs text-err sm:inline">{reason}</span> : null}
        <ActionButton label="Remettre prête" tone="primary" onRun={() => post.run()} />
      </div>
      <FeedbackLine feedback={post.feedback} />
    </li>
  )
}

function OtherRow({ entry }: { entry: InboxEntry }) {
  return (
    <li className="flex min-h-[38px] items-center gap-3 rounded-sm px-2 hover:bg-card">
      <StatusIcon status="pending" size={12} />
      <span className="min-w-0 flex-1 truncate text-ink">{entry.title}</span>
      {entry.detail ? <span className="truncate text-xs text-ink-faint">{entry.detail}</span> : null}
    </li>
  )
}

function QuotaMeter({ label, percent, level, sub }: { label: string; percent: number | null; level: GaugeLevel; sub: string }) {
  const hi = level === 'warn' || level === 'danger'
  const value = percent ?? 0
  return (
    <div className="grid grid-cols-[1fr_auto] gap-x-2 gap-y-0.5 py-1.5">
      <span className="text-[12.5px] text-ink">{label}</span>
      <span className="text-right font-mono text-xs text-ink tabular-nums">
        {percent === null ? '—' : `${percent} % utilisé`}
        {level === 'danger' ? ' · attention' : ''}
      </span>
      <div
        className="col-span-2 relative h-1.5 overflow-hidden rounded-xs bg-raised"
        role="meter"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={value}
      >
        <div className={`h-full rounded-xs ${hi ? 'bg-accent' : 'bg-ink-muted'}`} style={{ width: `${value}%` }} />
      </div>
      <span className="col-span-2 text-[11.5px] text-ink-faint">{sub}</span>
    </div>
  )
}

function ClaudeQuotaRow({ label, utilization, resetsAtMs, limit }: { label: string; utilization: number | null; resetsAtMs: number | null; limit: number }) {
  const reset = useTicker((nowMs) => resetLabel(resetsAtMs, nowMs))
  const model = computeGauge({ utilization, resetsAtMs, limit }, reset === RESET_PASSED)
  return <QuotaMeter label={label} percent={model.percent} level={model.level} sub={reset} />
}

const QuotasSection = memo(function QuotasSection() {
  const budget = useDispatcherBudget(selectBudget)
  const needsHistory = budget.isSuccess && budget.data.live === null
  const history = useLastRateLimit(needsHistory)
  const inputs = gaugeInputs(budget.data, needsHistory ? history.data : null)
  const quotas = useSubscriptionQuotas()
  const nowMs = useTicker((now) => Math.floor(now / 60_000) * 60_000)
  const others = (quotas.data ?? []).filter((q) => q.subscription !== 'claude')

  return (
    <section aria-label="Quotas" className="flex flex-col gap-1">
      <SectionHeader
        title="Quotas"
        right={
          <Link to="/budget" className={`hover:text-accent ${TOUCH_LINK}`}>
            Fenêtres glissantes
          </Link>
        }
      />
      <ClaudeQuotaRow label="Claude · 5 h" {...inputs.fiveHour} />
      <ClaudeQuotaRow label="Claude · 7 j" {...inputs.sevenDay} />
      {others.map((quota) => {
        const name = quota.subscription === 'antigravity' ? 'Antigravity' : quota.subscription
        const rows = [
          { suffix: '5 h', win: quota.fiveHour },
          { suffix: '7 j', win: quota.weekly },
        ].filter((r): r is { suffix: string; win: NonNullable<typeof quota.fiveHour> } => r.win !== null)
        return rows.map(({ suffix, win }) => (
          <QuotaMeter
            key={`${quota.subscription}-${suffix}`}
            label={`${name} · ${suffix}`}
            percent={win.usedPercent}
            level={win.level === 'critical' ? 'danger' : win.level}
            sub={resetIn(win.resetsAt, nowMs)}
          />
        ))
      })}
    </section>
  )
})

function UnityBody({ status }: { status: UnityStatus }) {
  const compile = status.lastCompile
  const holder = status.lock.held ? status.lock.holder : null
  return (
    <dl className="mt-2 grid grid-cols-[70px_1fr] gap-x-2 gap-y-1.5 text-xs">
      <dt className="text-ink-faint">Éditeur</dt>
      <dd className="flex items-center gap-2 text-ink">
        <StatusDot tone={status.editor.running ? 'ok' : 'muted'} />
        {status.editor.running ? 'ouvert' : 'fermé'}
      </dd>
      <dt className="text-ink-faint">Verrou</dt>
      <dd className="truncate text-ink">
        {status.lock.held ? (holder ? `${ticketLabel(holder.ticketKey)} · ${holder.stepId}` : 'pris, détenteur inconnu') : 'libre'}
      </dd>
      <dt className="text-ink-faint">Compile</dt>
      <dd className="flex items-center gap-2 text-ink">
        {compile ? (
          <>
            <StatusDot tone={compile.ok ? 'ok' : 'danger'} />
            {compile.ok ? 'réussie' : `${compile.errors.length} erreur${compile.errors.length > 1 ? 's' : ''}`}
            <span className="text-ink-faint">{formatDateTime(compile.finishedAt)}</span>
          </>
        ) : (
          <span className="text-ink-faint">aucune</span>
        )}
      </dd>
    </dl>
  )
}

const UnitySection = memo(function UnitySection() {
  const query = useUnityStatus()
  if (query.isError) return null
  return (
    <section aria-label="Unity">
      <SectionHeader
        title="Unity"
        right={
          <Link to="/unity" className={`hover:text-accent ${TOUCH_LINK}`}>
            Détail
          </Link>
        }
      />
      <Async query={query} what="État de l'éditeur Unity">
        {(status) => <UnityBody status={status} />}
      </Async>
    </section>
  )
})

export default function HomePage() {
  const tickets = useTickets()
  const inbox = useInbox()
  const costs = useTicketCostMap(ALL_COSTS).data
  const paused = useDispatcherPaused()
  const list = tickets.data ?? NO_TICKETS
  const entries = inbox.data ?? NO_ENTRIES
  const summary = useMemo(() => summarize(list), [list])
  const groups = useMemo(() => groupInbox(entries, list), [entries, list])
  const inboxCount = inboxTotal(groups)

  const validationRows = useMemo(() => {
    const rows: React.ReactNode[] = []
    for (const item of groups.merges) rows.push(<DecisionRow key={keyOf(item)} decision={item} approve="Merger" />)
    for (const entry of groups.questions) rows.push(<QuestionItem key={entry.sessionId ?? entry.fingerprint ?? entry.title} entry={entry} />)
    for (const item of groups.budget) rows.push(<DecisionRow key={keyOf(item)} decision={item} approve="Autoriser" reject="Refuser" />)
    for (const item of groups.decisions) rows.push(<DecisionRow key={keyOf(item)} decision={item} approve="Approuver" reject="Rejeter" />)
    for (const ticket of groups.blocked) rows.push(<BlockedRow key={ticket.key} ticket={ticket} />)
    for (const entry of groups.others) rows.push(<OtherRow key={entry.fingerprint ?? `${entry.kind}-${rows.length}`} entry={entry} />)
    return rows.slice(0, HOME_INBOX_MAX)
  }, [groups])

  const queueTickets = useMemo(
    () => [...summary.board.queued, ...summary.board.ready].slice(0, QUEUE_MAX),
    [summary.board.queued, summary.board.ready],
  )
  const queueTotal = summary.board.queued.length + summary.board.ready.length

  const activeCostTotal = useMemo(() => {
    if (!costs) return 0
    return summary.active.reduce((sum, t) => sum + (costs[t.key]?.costUsd ?? 0), 0)
  }, [costs, summary.active])

  return (
    <div className="flex min-h-full w-full flex-col">
      <PageHeader title="Accueil" />
      {tickets.isError ? <p className="px-4 pt-3 text-err">Tickets illisibles : {tickets.error.message}</p> : null}
      <div className="grid min-h-0 flex-1 lg:grid-cols-[minmax(0,1fr)_320px]">
        <div className="flex min-w-0 flex-col gap-4 px-4 py-3">
          <section aria-label="Runs en cours" className="flex flex-col">
            <SectionHeader
              title="Runs en cours"
              count={summary.active.length}
              right={activeCostTotal > 0 ? <>Coût actif <span className="font-mono text-ink-muted">{formatUsd(activeCostTotal)}</span></> : undefined}
            />
            {tickets.isPending ? <p className="py-2 text-xs text-ink-faint">Chargement…</p> : null}
            {tickets.isSuccess && summary.active.length === 0 ? (
              <EmptyState compact icon="play" title="Aucun flow actif.">
                <Link to="/board" className={`${BUTTON} mt-1`}>
                  Lancer depuis le board
                </Link>
              </EmptyState>
            ) : null}
            {summary.active.length > 0 ? (
              <ul>
                {summary.active.map((ticket) => {
                  const c = costs?.[ticket.key]
                  const costStr = c?.costUsd ? formatUsd(c.costUsd) : costLabel(c)
                  return <ActiveRow key={ticket.key} ticket={ticket} cost={costStr} />
                })}
              </ul>
            ) : null}
          </section>

          <section aria-label="Tickets à valider" className="flex flex-col">
            <SectionHeader
              title="Tickets à valider"
              count={inboxCount}
              right={
                <Link to="/inbox" className={`hover:text-accent ${TOUCH_LINK}`}>
                  {inboxCount > HOME_INBOX_MAX ? `Voir l'inbox (${inboxCount})` : 'Inbox'}
                </Link>
              }
            />
            {inbox.isPending ? <p className="py-2 text-xs text-ink-faint">Chargement…</p> : null}
            {inbox.isSuccess && inboxCount === 0 ? <EmptyState compact title="Rien n'attend de décision." /> : null}
            {validationRows.length > 0 ? <ul className="divide-y divide-line/60">{validationRows}</ul> : null}
          </section>

          <section aria-label="File d'attente" className="flex flex-col">
            <SectionHeader
              title="File d'attente"
              count={queueTotal}
              right={paused ? 'Dispatcher en pause · rien ne démarre' : undefined}
            />
            {queueTickets.length === 0 ? (
              <p className="py-2 text-xs text-ink-faint">Aucun ticket en attente.</p>
            ) : (
              <ul>
                {queueTickets.map((ticket) => {
                  const costStr = costLabel(costs?.[ticket.key])
                  return (
                    <li key={ticket.key} className="flex h-[34px] pointer-coarse:h-11 items-center gap-3 rounded-sm px-2 hover:bg-card">
                      <StatusIcon status="pending" size={12} />
                      <span className="w-12 shrink-0 font-mono text-xs text-ink-muted">{ticketNumber(ticket)}</span>
                      <Link to="/issue/$key" params={{ key: ticket.key }} className="min-w-0 flex-1 truncate text-ink hover:text-accent pointer-coarse:py-3">
                        {displayTitle(ticket.summary)}
                      </Link>
                      <span className="min-w-10 shrink-0 whitespace-nowrap text-right font-mono text-xs text-ink-muted">{ticket.priority ?? ''}</span>
                      {costStr ? <span className="hidden w-40 shrink-0 whitespace-nowrap text-right font-mono text-xs text-ink-muted tabular-nums sm:inline">{costStr}</span> : null}
                    </li>
                  )
                })}
              </ul>
            )}
          </section>
        </div>

        <aside className="flex min-w-0 flex-col gap-4 border-t border-line bg-panel px-4 py-3 lg:border-t-0 lg:border-l">
          <QuotasSection />
          <UnitySection />
        </aside>
      </div>
    </div>
  )
}


