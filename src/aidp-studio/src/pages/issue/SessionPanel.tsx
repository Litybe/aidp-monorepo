import { useSession } from '../../api/f1queries'
import { questionSummary } from '../sessions/QuestionLine'
import { QuestionForm } from './QuestionForm'
import { useSessionStream } from './stream'

export { QuestionForm } from './QuestionForm'

const KIND_STYLE = {
  user: 'text-ink-soft',
  text: 'text-ink',
  tool: 'text-accent',
  question: 'text-accent',
  result: 'text-ok',
  done: 'text-ink-faint',
  image: 'text-ink-faint',
  review: 'text-ink-faint',
} as const

/** Live view of the current session: bounded ring of lines, pending question with its answer form. */
export function SessionPanel({ sessionId }: { sessionId: string | null }) {
  const info = useSession(sessionId)
  const stream = useSessionStream(sessionId, info.data !== undefined)
  if (sessionId === null) return <p className="text-sm text-ink-faint">Aucune session en cours.</p>
  const question = info.data?.pendingQuestion
  return (
    <div className="space-y-2">
      {question ? <QuestionForm key={question.toolUseId} sessionId={sessionId} toolUseId={question.toolUseId} questions={question.questions} /> : null}
      {info.isError ? (
        <p className="text-xs text-ink-faint">Session indisponible (run natif ou route absente).</p>
      ) : null}
      {stream.status === 'unavailable' ? <p className="text-xs text-ink-faint">Flux indisponible.</p> : null}
      <ol
        className="max-h-72 overflow-auto rounded-md border border-line bg-canvas p-2 font-mono text-xs"
        aria-label="Flux de la session"
        data-testid="stream"
      >
        {stream.lines.map((line) => (
          <li key={line.id} className={`whitespace-pre-wrap ${line.isError ? 'text-err' : KIND_STYLE[line.kind]}`}>
            {line.kind === 'tool' ? `› ${line.text}` : line.kind === 'question' ? questionSummary(line) : line.text}
          </li>
        ))}
      </ol>
    </div>
  )
}
