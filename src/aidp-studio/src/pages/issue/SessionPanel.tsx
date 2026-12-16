import { useState } from 'react'
import { apiPost, routes, useApiAction } from '../../api/actions'
import { useSession } from '../../api/f1queries'
import type { AskQuestion } from '../../api/types'
import { FeedbackLine } from '../../components/ActionControls'
import { BUTTON, BUTTON_PRIMARY, BUTTON_SOFT } from '../../components/ui/classes'
import { useSessionStream } from './stream'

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

/** Multi-select answers are the picked labels joined with this. */
const MULTI_SEP = ', '

export function QuestionForm({
  sessionId,
  questions,
}: {
  sessionId: string
  questions: readonly AskQuestion[]
}) {
  const [answers, setAnswers] = useState<Record<string, string>>({})
  const reply = useApiAction((body: unknown) => apiPost(routes.sessionReply(sessionId), body))
  const ready = questions.every((question) => (answers[question.question] ?? '').trim() !== '')
  const set = (question: string, value: string) => setAnswers((current) => ({ ...current, [question]: value }))
  const toggle = (question: AskQuestion, label: string) => {
    const now = (answers[question.question] ?? '').split(MULTI_SEP).filter(Boolean)
    if (!question.multiSelect) return set(question.question, label)
    set(question.question, (now.includes(label) ? now.filter((x) => x !== label) : [...now, label]).join(MULTI_SEP))
  }
  return (
    <form
      className="space-y-2 rounded-card border border-accent/50 bg-accent-soft p-3"
      onSubmit={(event) => {
        event.preventDefault()
        reply.run({
          answers: Object.fromEntries(
            questions.map((question) => [question.question, { answer: answers[question.question] ?? '' }]),
          ),
        })
      }}
    >
      {questions.map((question) => (
        <fieldset key={question.question} className="space-y-1">
          <legend className="text-sm font-medium text-ink">{question.question}</legend>
          {question.options?.map((option) => {
            const picked = (answers[question.question] ?? '').split(MULTI_SEP).includes(option.label)
            return (
              <button
                key={option.label}
                type="button"
                aria-pressed={picked}
                className={`${picked ? BUTTON_PRIMARY : BUTTON} mr-2 mb-1 min-h-11`}
                onClick={() => toggle(question, option.label)}
              >
                {option.label}
              </button>
            )
          })}
          <input
            aria-label={`Réponse : ${question.question}`}
            className="block w-full rounded border border-line-strong bg-card px-2 py-1 text-sm text-ink"
            value={answers[question.question] ?? ''}
            onChange={(event) => set(question.question, event.target.value)}
          />
        </fieldset>
      ))}
      <button
        type="submit"
        disabled={!ready || reply.feedback.pending}
        className={`${BUTTON_SOFT} min-h-11`}
      >
        Répondre
      </button>
      <FeedbackLine feedback={reply.feedback} />
    </form>
  )
}

/** Live view of the current session: bounded ring of lines, pending question with its answer form. */
export function SessionPanel({ sessionId }: { sessionId: string | null }) {
  const info = useSession(sessionId)
  const stream = useSessionStream(sessionId, info.data !== undefined)
  if (sessionId === null) return <p className="text-sm text-ink-faint">Aucune session en cours.</p>
  const question = info.data?.pendingQuestion
  return (
    <div className="space-y-2">
      {question ? <QuestionForm sessionId={sessionId} questions={question.questions} /> : null}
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
          <li key={line.id} className={`whitespace-pre-wrap ${KIND_STYLE[line.kind]}`}>
            {line.kind === 'tool' ? `› ${line.text}` : line.text}
          </li>
        ))}
      </ol>
    </div>
  )
}
