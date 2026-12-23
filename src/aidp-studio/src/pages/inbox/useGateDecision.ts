import { gateDecision, stepChoices, useApiAction } from '../../api/actions'
import { useFlow } from '../../api/f1queries'
import { apiPost } from '../../api/http'
import type { FlowDecision } from '../../api/types'

/** The open gate of a flow decision and the action that answers it. */
export function useGateDecision(decision: FlowDecision) {
  // The inbox entry does not carry the step's choices: an ok / ko step (fix_approval) is read from the flow.
  const inbox = useFlow(decision.key).data?.inbox
  const gate = inbox?.findLast((item) => item.step === decision.stepId && !item.resolved_at)
  const post = useApiAction((verb: 'approve' | 'reject') => {
    const request = gateDecision(decision.key, decision.stepId, verb === 'approve', stepChoices(inbox, decision.stepId))
    return apiPost(request.path, request.body)
  })
  return { gate, post }
}
