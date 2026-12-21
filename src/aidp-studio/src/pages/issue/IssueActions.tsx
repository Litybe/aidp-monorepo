import { useState } from 'react'
import { useTicketPr } from '../../api/f1queries'
import { recordFlowToggle } from '../../api/flowUndo'
import { apiPost, gateDecision, routes, stepChoices, takesVerdict, useApiAction } from '../../api/actions'
import type { FlowRun, Ticket } from '../../api/types'
import { ActionButton, FeedbackLine } from '../../components/ActionControls'
import { BUTTON, BUTTON_DANGER, INPUT, SELECT } from '../../components/ui/classes'
import { ticketNumber } from '../board/columns'
import { RejectMergeModal, resolveRejectPr } from './RejectMergeModal'
import { useRecovery } from './Unblock'
import { canAbort } from './unblockState'

const ACTIVE = new Set(['running', 'pausing', 'waiting_human', 'waiting_external'])

function ManualForm({ flowKey }: { flowKey: string }) {
  const [mode, setMode] = useState<'action' | 'pipeline'>('action')
  const [name, setName] = useState('')
  const manual = useApiAction((body: unknown) => apiPost(routes.flowManual(flowKey), body))
  return (
    <form
      className="flex flex-wrap items-center gap-2 border-t border-line pt-3"
      onSubmit={(event) => {
        event.preventDefault()
        if (name.trim() !== '') manual.run({ [mode]: name.trim() })
      }}
    >
      <select
        aria-label="Type de lancement manuel"
        className={`${SELECT} py-1 text-xs`}
        value={mode}
        onChange={(event) => setMode(event.target.value as 'action' | 'pipeline')}
      >
        <option value="action">Action</option>
        <option value="pipeline">Pipeline</option>
      </select>
      <input
        aria-label="Nom de l'action ou du pipeline"
        className={`${INPUT} py-1 text-xs`}
        value={name}
        onChange={(event) => setName(event.target.value)}
        placeholder="ex. fix-review"
      />
      <button
        type="submit"
        disabled={name.trim() === '' || manual.feedback.pending}
        className={BUTTON}
      >
        Lancer
      </button>
      <FeedbackLine feedback={manual.feedback} />
    </form>
  )
}

/** The gate decision (approve / reject, or ok / ko through verdict), shown on the highlighted human step of the flow page. */
export function GateActions({ flow, ticket, body }: { flow: FlowRun; ticket?: Ticket | undefined; body?: string | undefined }) {
  const post = useApiAction((request: { path: string; body?: unknown }) => apiPost(request.path, request.body))
  const [rejectOpen, setRejectOpen] = useState(false)
  const current = flow.current ?? null
  const isMergeGate = current === 'merge_approval'
  const prStatus = useTicketPr(ticket?.key ?? flow.key, isMergeGate)
  if (!current || flow.steps[current]?.status !== 'waiting_human') return null
  const choices = stepChoices(flow.inbox, current)
  const verdict = takesVerdict(choices)
  const mergePr = isMergeGate ? resolveRejectPr(flow, prStatus.data) : null
  const run = (yes: boolean) => () => post.run(gateDecision(flow.key, current, yes, choices))
  return (
    <div className="flex flex-wrap items-center gap-2">
      <ActionButton label="Approuver" tone="primary" icon="check" onRun={run(true)} />
      {mergePr ? (
        <button type="button" className={BUTTON_DANGER} onClick={() => setRejectOpen(true)}>
          Rejeter
        </button>
      ) : (
        <ActionButton
          label="Rejeter"
          tone="danger"
          confirm={verdict ? `Rejeter ${current} ?` : `Rejeter ${current} ? Le flow s'arrête.`}
          onRun={run(false)}
        />
      )}
      <FeedbackLine feedback={post.feedback} />
      {rejectOpen && mergePr ? (
        <RejectMergeModal flow={flow} step={current} ticket={ticket} body={body} pr={mergePr} onClose={() => setRejectOpen(false)} />
      ) : null}
    </div>
  )
}

/** Flow-level actions: pause/resume, abort, branch update, manual launch (retry/skip live on the step rows). */
export function IssueActions({ flow, ticket, pr }: { flow: FlowRun; ticket: Ticket; pr?: { repo: string; number: number } | null }) {
  const post = useApiAction((request: { path: string; body?: unknown }) => apiPost(request.path, request.body))
  const { recovery } = useRecovery(ticket, flow)
  const run = (path: string, body?: unknown, onSuccess?: () => void) => () =>
    post.run(body === undefined ? { path } : { path, body }, onSuccess ? { onSuccess } : undefined)
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-2">
        {ACTIVE.has(flow.status) ? <ActionButton label="Pause du flow" icon="pause" onRun={run(routes.flowPause(flow.key), undefined, () => recordFlowToggle(flow.key, true))} /> : null}
        {flow.status === 'paused' || flow.status === 'pausing' ? (
          <ActionButton label="Reprendre le flow" tone="primary" icon="play" onRun={run(routes.flowResume(flow.key), undefined, () => recordFlowToggle(flow.key, false))} />
        ) : null}
        {canAbort(flow.status) && !recovery.abort ? (
          <ActionButton
            label="Annuler le flow"
            tone="danger"
            confirm={`Annuler le flow de ${ticketNumber(ticket)} ?`}
            onRun={run(routes.flowAbort(flow.key))}
          />
        ) : null}
        {pr ? <ActionButton label="Mettre à jour la branche" icon="merge" onRun={run(routes.prUpdateBranch, { repo: pr.repo, number: pr.number })} /> : null}
        <FeedbackLine feedback={post.feedback} />
      </div>
      <details className="text-xs text-ink-muted">
        <summary className="inline-block min-h-10 cursor-pointer py-2 select-none">Lancement manuel</summary>
        <div className="mt-1">
          <ManualForm flowKey={flow.key} />
        </div>
      </details>
    </div>
  )
}
