import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router'
import { useMemo, useState } from 'react'
import type { CiTestsReport } from '../../api/generated/CiTestsReport'
import { isMissing } from '../../api/http'
import { ticketMayHavePr, useCiTests, useFlow, useTicket, useTicketCost, useTicketPr } from '../../api/f1queries'
import type { FlowRun, Ticket } from '../../api/types'
import { StatusIcon } from '../../components/StatusIcon'
import { LaunchRunButton } from '../../components/run/LaunchButtons'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'
import { formatDateTime } from '../../lib/format'
import { isActiveFlow, FLOW_LABEL, flowIconStatus } from '../../lib/status'
import { safeUrl } from '../../lib/safeUrl'
import { COLUMN_TONE, COLUMNS, columnOf, routeOf, ticketNumber } from '../board/columns'
import { ComplexitySelect } from '../board/ComplexitySelect'
import { ForceMove } from '../board/ForceMove'
import { RouteBadge } from '../board/RouteBadge'
import { costLabel, flowPillOf } from '../board/TicketCard'
import { ticketIconStatus } from '../board/ticketStatus'
import { type Activity, ActivityTab, HeaderLiveness, sessionRefs, useLiveness, useSessionActivity } from './activity'
import { CiBadge } from './ci/CiBadge'
import { CiTab } from './ci/CiTab'
import { ciCounts, isAtCiStep } from './ci/ciModel'
import { CostSection } from './CostSection'
import { DoctorPanel } from './DoctorPanel'
import { runIdsOf } from './flowTimeline'
import { IssueActions } from './IssueActions'
import { Markdown } from './markdown'
import { NEEDS_ATTENTION } from './liveness'
import { RejectMergeModal, resolveRejectPr } from './RejectMergeModal'
import { isMergePending, MergeOverview } from './merge/MergeOverview'
import { MergeStateBadge } from './MergeStateBadge'
import { type TabDef, TabPanel, Tabs } from '../../components/ui/Tabs'
import { ArtifactsTab, AssumptionsTab, JournalTab, ProofsTab } from './tabs'
import { Duration } from './StepList'
import { isLive } from '../sessions/sessionState'
import { GateCard, Timeline } from './Timeline'
import { UnblockBlock, useRecovery } from './Unblock'
import { Skeleton } from '../../components/ui/Skeleton'

export type IssueTabId = 'resume' | 'pr' | 'deroule' | 'ci' | 'activite' | 'artefacts' | 'preuves' | 'hypotheses' | 'journal' | 'couts'

const TAB_LABEL: Record<IssueTabId, string> = {
  resume: 'Résumé',
  pr: 'PR',
  deroule: 'Déroulé',
  ci: 'CI',
  activite: 'Activité',
  artefacts: 'Artefacts',
  preuves: 'Preuves',
  hypotheses: 'Hypothèses',
  journal: 'Journal',
  couts: 'Coûts',
}
const FLOW_TABS: readonly IssueTabId[] = ['resume', 'pr', 'deroule', 'ci', 'activite', 'artefacts', 'preuves', 'hypotheses', 'journal', 'couts']
const NO_FLOW_TABS: readonly IssueTabId[] = ['resume', 'pr', 'couts']
const PANEL_PREFIX = 'issue'

const isTabId = (value: unknown): value is IssueTabId => typeof value === 'string' && value in TAB_LABEL

const BLOCKED_STEP = new Set(['failed', 'escalated'])
const MERGE_STEP = 'merge_approval'

/** Step needing a human: failed, escalated or waiting for a decision. */
function hasBlockedStep(flow: FlowRun | undefined): boolean {
  return flow ? Object.values(flow.steps).some((step) => BLOCKED_STEP.has(step.status) || step.status === 'waiting_human') : false
}

function Header({ ticket, flow, activity, ci }: { ticket: Ticket; flow: FlowRun | undefined; activity: Activity; ci: CiTestsReport | null | undefined }) {
  const pr = useTicketPr(ticket.key, ticketMayHavePr(ticket, flow)).data
  const total = costLabel(useTicketCost(ticket.key).data)
  const flowPr = flow?.pr ?? null
  const flowActive = flow ? isActiveFlow(flow.status) : false
  const prNumber = pr?.number ?? flowPr?.number
  const prUrl = safeUrl(pr?.url ?? flowPr?.url)
  const ticketUrl = safeUrl(ticket.url)
  const prRepo = pr?.repo ?? flowPr?.repository ?? ''
  const updatable = prNumber !== undefined && prRepo !== '' && !/merged|closed/i.test(pr?.state ?? '')
  const status = flow ? flowIconStatus(flow.status) : ticketIconStatus(ticket)
  const column = columnOf(ticket)
  const columnLabel = COLUMNS.find((entry) => entry.id === column)?.label
  const flowPill = flow ? flowPillOf(flow.status, flow.current ? flow.steps[flow.current]?.reason : null) : undefined
  return (
    <header className="space-y-2 rounded-card border border-line bg-card p-3">
      <Link to="/board" className="-my-2 inline-flex min-h-10 items-center gap-1 text-xs text-ink-faint hover:text-ink-muted">
        <Icon name="chevronLeft" size={12} />
        Board
      </Link>
      <div className="flex flex-wrap items-start gap-3">
        <RouteBadge route={routeOf(ticket)} size="md" />
        <h1 className="flex min-w-0 flex-1 basis-60 items-start gap-2 text-xl leading-snug font-semibold tracking-tight text-ink">
          <StatusIcon status={status} size={20} className="mt-1" />
          <span className="min-w-0">
            <span className="font-mono text-base text-ink-faint">{ticketNumber(ticket)}</span> {ticket.summary}
          </span>
        </h1>
        <div className="flex items-center gap-2">
          {ticketUrl ? (
            <a
              href={ticketUrl}
              target="_blank"
              rel="noreferrer noopener"
              className="flex size-10 items-center justify-center rounded-md text-ink-faint hover:bg-raised hover:text-ink"
              aria-label="Ouvrir sur GitHub"
              title="Ouvrir sur GitHub"
            >
              <Icon name="github" size={16} />
            </a>
          ) : null}
          {flowActive ? null : <LaunchRunButton ticket={ticket} label="Lancer un run…" />}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5 text-xs text-ink-muted">
        {column && columnLabel ? (
          <Pill tone={COLUMN_TONE[column]} dot>
            {columnLabel}
          </Pill>
        ) : null}
        {flowPill ? <Pill tone={flowPill.tone}>{flowPill.label}</Pill> : null}
        <HeaderLiveness activity={activity} />
        <CiBadge report={ci} atCiStep={flow ? isAtCiStep(flow) : false} />
        {prNumber !== undefined ? (
          <Pill tone="accent">
            <Icon name="merge" size={12} />
            {prUrl ? (
              <a href={prUrl} target="_blank" rel="noreferrer noopener" className="hover:underline">
                PR #{prNumber}
              </a>
            ) : (
              `PR #${prNumber}`
            )}
          </Pill>
        ) : null}
        <MergeStateBadge pr={pr} />
        {total ? (
          <span className="flex items-center gap-1" title="Coût total">
            <Icon name="budget" size={12} className="text-ink-faint" />
            {total}
          </span>
        ) : null}
      </div>
      {flow ? <IssueActions flow={flow} ticket={ticket} pr={updatable ? { repo: prRepo, number: prNumber } : null} /> : null}
    </header>
  )
}

function Summary({ ticket, body, flow, onFix }: { ticket: Ticket; body: string | undefined; flow: FlowRun | undefined; onFix: (step: string) => void }) {
  const pr = useTicketPr(ticket.key, ticketMayHavePr(ticket, flow)).data
  const rejected = flow?.steps[MERGE_STEP]?.reason === 'rejected' && flow.status !== 'done' && flow.status !== 'aborted'
  const canFix = rejected && resolveRejectPr(flow, pr) !== null
  const lane = ticket.phase === 'to-test' || ticket.phase === 'testing' ? 'test' : ticket.phase === 'dev' ? 'dev' : null
  return (
    <>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5 text-xs text-ink-muted">
        {flow ? <span className="font-mono text-ink-soft">{flow.def.id}</span> : null}
        {flow ? <span>{FLOW_LABEL[flow.status] ?? flow.status}</span> : <span className="font-mono text-ink-faint">{ticket.status}</span>}
        {lane ? <span className="rounded border border-line px-1.5">{`voie ${lane}`}</span> : null}
        {flow?.started_at ? (
          <span>
            <Duration start={flow.started_at} end={flow.ended_at} />
            {` · début ${formatDateTime(flow.started_at)}`}
          </span>
        ) : null}
        {ticket.milestone ? <span>{ticket.milestone.title}</span> : null}
        {pr?.number !== undefined ? (
          <span>
            {pr.state ? `PR ${pr.state}` : ''}
            {typeof pr.additions === 'number' ? ` · +${pr.additions} −${pr.deletions ?? 0}` : ''}
            {typeof pr.changedFiles === 'number' ? ` · ${pr.changedFiles} fichiers` : ''}
          </span>
        ) : null}
      </div>
      <div className="flex items-center gap-2 text-xs text-ink-muted">
        <span>Complexité</span>
        <ComplexitySelect ticket={ticket} className="h-6 text-xs" />
      </div>
      <UnblockBlock ticket={ticket} flow={flow} onFix={canFix ? () => onFix(MERGE_STEP) : undefined} />
      <ForceMove ticket={ticket} />
      {body ? (
        <section aria-label="Description de l'issue" className="rounded-card border border-line bg-card text-sm text-ink-muted">
          <h2 className="px-4 pt-2 text-sm font-medium text-ink">Description de l'issue</h2>
          <div className="px-4 py-3">
            <Markdown source={body} />
          </div>
        </section>
      ) : null}
    </>
  )
}

interface ViewProps {
  ticket: Ticket
  body: string | undefined
  flow: FlowRun | undefined
  flowError: string | null
}

function IssueView({ ticket, body, flow, flowError }: ViewProps) {
  const runIds = useMemo(() => runIdsOf(flow), [flow])
  const refs = useMemo(() => (flow ? sessionRefs(flow) : []), [flow])
  const currentId = refs[0]?.id ?? null
  const activity = useSessionActivity(currentId)
  const liveness = useLiveness(activity)
  const { recovery } = useRecovery(ticket, flow)
  const ci = useCiTests(ticket.key, Boolean(flow))
  const ciFailed = ci.data ? ciCounts(ci.data.platforms).failed : 0
  // Held here: the gate and the unblock block unmount when the flow changes state.
  const [rejectDialog, setRejectDialog] = useState<{ step: string; resume: boolean } | null>(null)
  const prData = useTicketPr(ticket.key, ticketMayHavePr(ticket, flow)).data
  const rejectPr = flow ? resolveRejectPr(flow, prData) : null
  const search = useSearch({ strict: false }) as { tab?: unknown }
  const navigate = useNavigate()

  const mergeWaiting = isMergePending(flow) || columnOf(ticket) === 'merge'
  const hasPr = mergeWaiting || Boolean(prData?.number ?? flow?.pr?.number)
  const available = (flow ? FLOW_TABS : NO_FLOW_TABS).filter((id) => id !== 'pr' || hasPr)
  const fallback: IssueTabId = flow && isLive(activity.info?.status) ? 'activite' : mergeWaiting ? 'pr' : 'resume'
  const selected = isTabId(search.tab) && available.includes(search.tab) ? search.tab : fallback
  const select = (tab: IssueTabId) => {
    void navigate({ to: '.', search: ((previous: Record<string, unknown>) => ({ ...previous, tab })) as never, replace: true })
  }

  const attention: Partial<Record<IssueTabId, string>> = {}
  if (recovery.needed) attention.resume = 'À débloquer'
  if (hasBlockedStep(flow)) attention.deroule = 'Étape bloquée ou en attente de décision'
  if (NEEDS_ATTENTION.has(liveness)) attention.activite = activity.awaitingReply ? "L'agent attend une réponse" : 'Session à vérifier'
  if (ciFailed) attention.ci = `${ciFailed} test(s) KO`
  const tabs: TabDef<IssueTabId>[] = available.map((id) => ({ id, label: TAB_LABEL[id], attention: attention[id], danger: id === 'ci' }))

  return (
    <>
      <Header ticket={ticket} flow={flow} activity={activity} ci={ci.data} />
      {flowError ? <p className={`text-sm ${flowError.startsWith('Pas de flow') ? 'text-ink-faint' : 'text-err'}`}>{flowError}</p> : null}
      {flow ? <GateCard flow={flow} ticket={ticket} onReject={(step) => setRejectDialog({ step, resume: false })} /> : null}
      <Tabs tabs={tabs} selected={selected} onSelect={select} label="Sections de l'issue" idPrefix={PANEL_PREFIX} />
      <TabPanel idPrefix={PANEL_PREFIX} id={selected}>
        {selected === 'resume' ? <Summary ticket={ticket} body={body} flow={flow} onFix={(step) => setRejectDialog({ step, resume: true })} /> : null}
        {selected === 'pr' ? <MergeOverview ticket={ticket} flow={flow} body={body ?? ''} /> : null}
        {flow && selected === 'deroule' ? (
          <>
            <Timeline key={flow.key} flow={flow} />
            <DoctorPanel flowKey={flow.key} />
          </>
        ) : null}
        {flow && selected === 'ci' ? (
          ci.isError && !isMissing(ci.error) ? (
            <p className="text-sm text-err">CI illisible : {ci.error.message}</p>
          ) : ci.isPending ? (
            <Skeleton />
          ) : (
            <CiTab report={ci.data ?? null} atCiStep={isAtCiStep(flow)} fetchedAt={ci.dataUpdatedAt} />
          )
        ) : null}
        {flow && selected === 'activite' ? <ActivityTab flow={flow} currentId={currentId} currentActivity={activity} /> : null}
        {flow && selected === 'artefacts' ? <ArtifactsTab runIds={runIds} /> : null}
        {flow && selected === 'preuves' ? <ProofsTab runIds={runIds} /> : null}
        {flow && selected === 'hypotheses' ? <AssumptionsTab runIds={runIds} /> : null}
        {flow && selected === 'journal' ? <JournalTab flowKey={flow.key} /> : null}
        {selected === 'couts' ? <CostSection ticketKey={ticket.key} /> : null}
      </TabPanel>
      {flow && rejectPr && rejectDialog ? (
        <RejectMergeModal
          flow={flow}
          step={rejectDialog.step}
          resume={rejectDialog.resume}
          ticket={ticket}
          body={body}
          pr={rejectPr}
          onClose={() => setRejectDialog(null)}
        />
      ) : null}
    </>
  )
}

export default function IssuePage() {
  const { key = '' } = useParams({ strict: false })
  const ticket = useTicket(key)
  const flow = useFlow(key)

  if (ticket.isPending) return <Skeleton />
  if (ticket.isError) {
    return isMissing(ticket.error) ? (
      <div className="mx-auto mt-10 max-w-md">
        <EmptyState icon="alert" title={`Issue ${key} introuvable.`} />
      </div>
    ) : (
      <p className="text-err">Issue illisible : {ticket.error.message}</p>
    )
  }
  const flowError = flow.isError ? (isMissing(flow.error) ? 'Pas de flow actif pour cette issue.' : `Flow illisible : ${flow.error.message}`) : null
  return (
    <section className="w-full space-y-4">
      <IssueView key={ticket.data.ticket.key} ticket={ticket.data.ticket} body={ticket.data.body} flow={flow.data} flowError={flowError} />
    </section>
  )
}
