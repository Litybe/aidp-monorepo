import { Link } from '@tanstack/react-router'
import { apiPost } from '../../api/http'
import { routes, useApiAction } from '../../api/actions'
import { useFlow } from '../../api/f1queries'
import type { SessionInfo } from '../../api/types'
import { ActionButton, FeedbackLine } from '../../components/ActionControls'
import { Icon } from '../../components/ui/Icon'
import { StepActions } from '../issue/Unblock'
import { isRunByWorkflow, isWorkflowSession } from './sessionList'
import { isLive } from './sessionState'

const TICKET_KEY = /^[A-Za-z]+-\d+$/
const FAILED_STEP = new Set(['failed', 'escalated'])

/** Retry or skip of the failed step the flow of the ticket is on. A live session holds the folder the retry needs. */
function FailedStep({ ticket, live }: { ticket: string; live: boolean }) {
  const flow = useFlow(ticket).data
  const step = flow?.current
  if (!flow || !step || flow.status === 'aborted' || !FAILED_STEP.has(flow.steps[step]?.status ?? '')) return null
  return (
    <>
      <span className="text-err">{`Étape ${step} en échec.`}</span>
      {live ? <span>Termine cette session pour pouvoir la relancer.</span> : <StepActions flowKey={flow.key} stepId={step} />}
    </>
  )
}

/** Above the conversation of a workflow session, or of a chat that resumed one: its ticket, who drives it, and how to unblock the workflow. */
export function WorkflowBar({ session }: { session: SessionInfo }) {
  const takeOver = useApiAction(() => apiPost(routes.sessionTakeOver(session.id)))
  const handBack = useApiAction(() => apiPost(routes.sessionHandBack(session.id)))
  const ticket = session.target && TICKET_KEY.test(session.target) ? session.target : null
  const automatic = isWorkflowSession(session)
  if (!automatic && !ticket) return null
  const live = isLive(session.status)
  const driven = isRunByWorkflow(session)
  return (
    <section aria-label="Workflow" className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1.5 rounded-sm border border-line bg-card px-3 py-1.5 text-xs text-ink-muted">
      <span className="flex min-w-0 items-center gap-1.5">
        <Icon name="bolt" size={12} className="shrink-0 text-accent" />
        {ticket ? (
          <Link to="/issue/$key" params={{ key: ticket }} className="font-mono text-ink underline-offset-2 hover:underline">
            {ticket}
          </Link>
        ) : null}
        {automatic && session.origin?.label ? <span className="truncate">{session.origin.label}</span> : null}
      </span>
      {automatic && live ? (
        driven ? (
          <ActionButton label="Prendre la main" icon="pause" disabled={takeOver.feedback.pending || session.status === 'cancelling'} onRun={() => takeOver.run()} />
        ) : (
          <>
            <span className="text-accent">Tu as la main, le workflow attend.</span>
            <ActionButton label="Rendre la main" icon="play" tone="primary" disabled={handBack.feedback.pending || session.status === 'cancelling'} onRun={() => handBack.run()} />
          </>
        )
      ) : null}
      {ticket && !(automatic && live) ? <FailedStep ticket={ticket} live={live} /> : null}
      <FeedbackLine feedback={takeOver.feedback} doneLabel="Session interrompue, à toi" />
      <FeedbackLine feedback={handBack.feedback} doneLabel="Main rendue au workflow" />
    </section>
  )
}
