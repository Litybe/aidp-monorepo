import { Button } from '../../components/ui/Button'
import { useEffect, useRef, useState } from 'react'
import { useSession } from '../../api/f1queries'
import type { AskQuestion } from '../../api/types'
import { FeedbackLine } from '../../components/ActionControls'
import { REPLY_SENT_LABEL, useSessionReply } from '../sessions/permission'
import { questionSummary } from '../sessions/QuestionLine'
import { useSessionStream } from './stream'

/** Answer option: wraps and left-aligns long labels (the shared BUTTON classes are `whitespace-nowrap`). */
const OPTION =
  'mr-2 mb-1 inline-block min-h-11 max-w-full rounded-sm border px-3 py-1.5 text-left text-[13px] font-medium break-words [overflow-wrap:anywhere] whitespace-normal transition-colors duration-120'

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

/** Previous / next question: a 40 px square, big enough for a finger. */
const STEP =
  'inline-flex size-10 shrink-0 items-center justify-center rounded-sm border border-line-strong bg-card text-lg leading-none text-ink transition-colors duration-120 hover:bg-raised disabled:cursor-default disabled:opacity-40 disabled:hover:bg-card'
/** One chip per question: its short name, ticked once answered. */
const CHIP = 'min-h-8 max-w-[18ch] truncate rounded-full border px-2.5 py-1 text-xs transition-colors duration-120'
const CHIP_CHARS = 24

/** The chip of a question: its header (`AskUserQuestion` gives a short one), else the start of the question. */
const chipLabel = (question: AskQuestion): string => {
  const label = question.header?.trim() || question.question
  return label.length > CHIP_CHARS ? `${label.slice(0, CHIP_CHARS)}…` : label
}

/** In a text field the arrow keys move the caret, so they do not change the question there. */
const isTyping = (target: EventTarget): boolean =>
  target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement || (target instanceof HTMLElement && target.isContentEditable)

/**
 * The answer form of a pending question. Several questions show one at a time: « Question i/n », ‹ › (and ← → outside a text
 * field), one chip per question ticked once answered; picking a single-choice option moves on to the next question still
 * unanswered. « Répondre » sends every answer at once, `{answers: {question: {answer}}}`.
 */
export function QuestionForm({
  sessionId,
  toolUseId,
  questions,
}: {
  sessionId: string
  toolUseId?: string | undefined
  questions: readonly AskQuestion[]
}) {
  const [answers, setAnswers] = useState<Record<string, string>>({})
  const [index, setIndex] = useState(0)
  const shown = useRef<HTMLFieldSetElement>(null)
  const advanced = useRef(false)
  const reply = useSessionReply(sessionId, toolUseId)
  const many = questions.length > 1
  const at = Math.min(index, questions.length - 1)
  const answered = (question: AskQuestion, from: Record<string, string> = answers) => (from[question.question] ?? '').trim() !== ''
  const missing = questions.filter((question) => !answered(question)).length
  const go = (next: number) => setIndex(Math.max(0, Math.min(questions.length - 1, next)))
  const set = (question: string, value: string) => setAnswers((current) => ({ ...current, [question]: value }))
  const toggle = (question: AskQuestion, label: string) => {
    const now = (answers[question.question] ?? '').split(MULTI_SEP).filter(Boolean)
    if (question.multiSelect) return set(question.question, (now.includes(label) ? now.filter((x) => x !== label) : [...now, label]).join(MULTI_SEP))
    const next = { ...answers, [question.question]: label }
    setAnswers(next)
    if (!many) return
    const order = questions.map((_, offset) => (at + 1 + offset) % questions.length)
    const after = order.find((candidate) => {
      const other = questions[candidate]
      return other !== undefined && !answered(other, next)
    })
    if (after === undefined) return
    advanced.current = true
    setIndex(after)
  }
  // After an automatic move the clicked option is gone: the focus goes to the new question, so the arrow keys keep working.
  useEffect(() => {
    if (!advanced.current) return
    advanced.current = false
    shown.current?.focus({ preventScroll: true })
  }, [at])
  const visible = many ? questions.slice(at, at + 1) : questions
  return (
    <form
      className="w-full max-w-full min-w-0 space-y-2 rounded-card border border-accent/50 bg-accent-soft p-3"
      onKeyDown={(event) => {
        if (!many || isTyping(event.target) || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
        if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
        event.preventDefault()
        go(at + (event.key === 'ArrowLeft' ? -1 : 1))
      }}
      onSubmit={(event) => {
        event.preventDefault()
        reply.run({
          answers: Object.fromEntries(
            questions.map((question) => [question.question, { answer: answers[question.question] ?? '' }]),
          ),
        })
      }}
    >
      {many ? (
        <div className="space-y-1.5">
          <div className="flex items-center gap-1.5">
            <Button variant="bare" className={STEP} aria-label="Question précédente" disabled={at === 0} onClick={() => go(at - 1)}>
              ‹
            </Button>
            <span className="min-w-[10ch] text-center text-xs font-medium text-ink-soft tabular-nums" aria-live="polite">
              {`Question ${at + 1}/${questions.length}`}
            </span>
            <Button variant="bare" className={STEP} aria-label="Question suivante" disabled={at === questions.length - 1} onClick={() => go(at + 1)}>
              ›
            </Button>
          </div>
          <div className="flex flex-wrap gap-1" role="group" aria-label="Questions">
            {questions.map((question, position) => {
              const done = answered(question)
              return (
                <Button
                  variant="bare"
                  key={question.question}
                  title={question.question}
                  aria-label={`Question ${position + 1} : ${chipLabel(question)}${done ? ' (répondue)' : ''}`}
                  aria-current={position === at ? 'step' : undefined}
                  className={`${CHIP} ${position === at ? 'border-accent bg-card font-medium text-ink' : 'border-line-strong bg-transparent text-ink-soft hover:bg-card'}`}
                  onClick={() => go(position)}
                >
                  {done ? <span className="text-ok">✓ </span> : null}
                  {chipLabel(question)}
                </Button>
              )
            })}
          </div>
        </div>
      ) : null}
      {visible.map((question) => (
        <fieldset key={question.question} ref={many ? shown : undefined} tabIndex={many ? -1 : undefined} className="m-0 min-w-0 space-y-1 border-0 p-0 outline-none">
          <legend className="max-w-full text-sm font-medium break-words [overflow-wrap:anywhere] text-ink">{question.question}</legend>
          {question.options?.map((option) => {
            const picked = (answers[question.question] ?? '').split(MULTI_SEP).includes(option.label)
            return (
              <Button
                variant="bare"
                key={option.label}
                aria-pressed={picked}
                className={`${OPTION} ${picked ? 'border-accent bg-accent text-on-accent hover:brightness-105' : 'border-line-strong bg-card text-ink hover:bg-raised'}`}
                onClick={() => toggle(question, option.label)}
              >
                {option.label}
              </Button>
            )
          })}
          <input
            aria-label={`Réponse : ${question.question}`}
            className="block w-full min-w-0 rounded border border-line-strong bg-card px-2 py-1 text-sm text-ink"
            value={answers[question.question] ?? ''}
            onChange={(event) => set(question.question, event.target.value)}
          />
        </fieldset>
      ))}
      <div className="flex flex-wrap items-center gap-2">
        <Button
          type="submit"
          disabled={missing > 0 || reply.locked}
          variant="soft"
          className="min-h-11"
        >
          Répondre
        </Button>
        {many && missing > 0 ? <span className="text-xs text-ink-faint">{`${missing} sans réponse`}</span> : null}
      </div>
      <FeedbackLine feedback={reply.feedback} doneLabel={REPLY_SENT_LABEL} keepDone />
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
