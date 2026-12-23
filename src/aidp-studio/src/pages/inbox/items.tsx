import { useSession } from '../../api/f1queries'
import type { FlowDecision, InboxEntry } from '../../api/types'
import { QuestionForm } from '../issue/SessionPanel'
import { PermissionPrompt } from '../sessions/PermissionPrompt'
import { permissionOf } from '../sessions/permission'

/** A question of a session with its answer form, as a hairline card. */
export function QuestionItem({ entry }: { entry: InboxEntry }) {
  const session = useSession(entry.sessionId ?? null).data
  const pending = session?.pendingQuestion
  const questions = pending?.questions
  const permission = questions ? permissionOf(questions) : null
  return (
    <li className="rounded-sm border border-line bg-card p-3">
      <p className="font-medium text-ink">{entry.title}</p>
      {entry.detail ? <p className="mt-0.5 text-xs text-ink-faint">{entry.detail}</p> : null}
      {entry.sessionId && questions ? (
        <div className="mt-2">
          {permission ? (
            <PermissionPrompt key={pending?.toolUseId} sessionId={entry.sessionId} toolUseId={pending?.toolUseId} question={permission.question} detail={permission.detail} />
          ) : (
            <QuestionForm key={pending?.toolUseId} sessionId={entry.sessionId} toolUseId={pending?.toolUseId} questions={questions} />
          )}
        </div>
      ) : null}
    </li>
  )
}

export const keyOf = (item: FlowDecision) => item.itemId ?? `${item.key}/${item.stepId}`
