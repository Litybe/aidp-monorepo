import type { StreamLine } from '../../api/types'
import { Icon } from '../../components/ui/Icon'
import { ALLOW, DENY, isPermissionQuestion } from './permission'

type ChatQuestion = NonNullable<StreamLine['questions']>[number]

/** The questions of a `question` line (an older line only has the first one, in `text`). */
const questionsOfLine = (line: StreamLine): ChatQuestion[] => (line.questions?.length ? line.questions : [{ question: line.text }])

/** An own entry of a record: a question or an answer named like an `Object` member (`constructor`) reads nothing. */
const own = <T,>(record: Readonly<Record<string, T>> | undefined, key: string): T | undefined => (record && Object.hasOwn(record, key) ? record[key] : undefined)

/** The tool a permission prompt is about: the first line of what it asks for. */
const toolOf = (question: ChatQuestion): string => question.detail?.split('\n', 1)[0]?.trim() ?? ''

/** The permission prompt of a line, or null for an `AskUserQuestion`. */
function permissionOfLine(line: StreamLine): { tool: string; answer: string | undefined } | null {
  const questions = questionsOfLine(line)
  const [only] = questions
  if (questions.length !== 1 || !only || !isPermissionQuestion(only.question)) return null
  return { tool: toolOf(only), answer: own(line.answers, only.question) }
}

const PERMISSION_ANSWER: Record<string, { label: string; tone: string }> = {
  [ALLOW]: { label: 'Autorisé', tone: 'text-ok' },
  [DENY]: { label: 'Refusé', tone: 'text-err' },
}

/** One line of text for a compact feed: the questions, and each answer once the user replied. */
export function questionSummary(line: StreamLine): string {
  const permission = permissionOfLine(line)
  if (permission) {
    const answer = permission.answer === undefined ? '' : ` → ${own(PERMISSION_ANSWER, permission.answer)?.label ?? permission.answer}`
    return `? Autorisation${permission.tool ? ` · ${permission.tool}` : ''}${answer}`
  }
  const questions = questionsOfLine(line)
  const answers = line.answers
  if (answers) return `? ${questions.map((item) => `${item.question} → ${own(answers, item.question) || '—'}`).join(' · ')}`
  return questions.length > 1 ? `? ${questions.length} questions : ${questions.map((item) => item.question).join(' · ')}` : `? ${line.text}`
}

/**
 * A question of the agent in the chat. While it waits it stays one line (the form under the feed takes the answer); once the
 * user replied, a card lists every question with the answer chosen. A tool permission prompt shows the tool and Autorisé / Refusé.
 */
export function QuestionLine({ line }: { line: StreamLine }) {
  const permission = permissionOfLine(line)
  if (permission) {
    const answer = permission.answer === undefined ? null : (own(PERMISSION_ANSWER, permission.answer) ?? { label: permission.answer, tone: 'text-ink' })
    return (
      <li className="flex min-w-0 items-center gap-1.5 text-xs text-ink-soft" aria-label="Autorisation d'outil">
        <Icon name="shield" size={13} className="shrink-0 text-accent" />
        <span className="shrink-0">{answer ? 'Autorisation' : 'Autorisation demandée'}</span>
        {permission.tool ? <span className="min-w-0 truncate font-mono text-ink-muted" title={permission.tool}>{permission.tool}</span> : null}
        {answer ? <span className={`shrink-0 font-medium ${answer.tone}`}>{`→ ${answer.label}`}</span> : null}
      </li>
    )
  }
  const questions = questionsOfLine(line)
  const answers = line.answers
  if (!answers) {
    return <li className="text-xs break-words text-accent [overflow-wrap:anywhere]">{questions.length > 1 ? `? ${questions.length} questions en attente de ta réponse` : `? ${line.text}`}</li>
  }
  return (
    <li className="max-w-[76ch] min-w-0 rounded-card border border-line bg-card px-3 py-2 text-xs" aria-label="Questions et réponses">
      <p className="font-medium text-accent">{`? ${questions.length > 1 ? `${questions.length} questions` : 'Question'} · répondu`}</p>
      <dl className="mt-1.5 space-y-2">
        {questions.map((item) => {
          const answer = own(answers, item.question) ?? ''
          return (
            <div key={item.question} className="min-w-0">
              <dt className="break-words text-ink-soft [overflow-wrap:anywhere]">
                {item.header ? <span className="mr-1.5 inline-block rounded-sm border border-line px-1 text-[10px] text-ink-faint">{item.header}</span> : null}
                {item.question}
              </dt>
              <dd className={`m-0 break-words whitespace-pre-wrap [overflow-wrap:anywhere] ${answer ? 'font-medium text-ink' : 'text-ink-faint'}`}>{`→ ${answer || 'sans réponse'}`}</dd>
            </div>
          )
        })}
      </dl>
    </li>
  )
}
