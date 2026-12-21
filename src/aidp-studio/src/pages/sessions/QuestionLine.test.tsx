import { render, screen, within } from '@testing-library/react'
import type { StreamLine } from '../../api/types'
import { linesOfEvent, replyOfEvent, StreamBuffer } from '../issue/stream'
import { QuestionLine, questionSummary } from './QuestionLine'

const recorded = (event: Record<string, unknown>) => ({ type: 'event', event: { ts: 1, ...event } })

const QUESTIONS = [
  { question: 'Que fait un clic sur un lien ?', header: 'Clic lien', options: [{ label: 'Navigateur', description: 'onglet' }] },
  { question: 'Construire la WebView ?', header: 'WebView', options: [{ label: 'Oui' }] },
]
const PERMISSION = [{ question: 'Allow this Claude action?', header: 'Claude permission', options: [{ label: 'Deny', description: 'Bash\n{"command":"ls"}' }, { label: 'Allow', description: 'Bash\n{"command":"ls"}' }] }]

/** Feeds events to a buffer the way the stream hook does. */
function feed(...events: unknown[]): StreamLine[] {
  const buffer = new StreamBuffer()
  for (const event of events) {
    buffer.push(linesOfEvent(event))
    const reply = replyOfEvent(event)
    if (reply) buffer.answer(reply.id, reply.answers)
  }
  return buffer.snapshot()
}

const renderLine = (line: StreamLine | undefined) => render(<ul>{line ? <QuestionLine line={line} /> : null}</ul>)

describe('question lines in the stream', () => {
  it('keeps every question of a recorded question event, and its id', () => {
    const [line] = linesOfEvent(recorded({ kind: 'question', toolUseId: 'q1', questions: QUESTIONS }))
    expect(line).toMatchObject({ kind: 'question', text: 'Que fait un clic sur un lien ?', toolUseId: 'q1' })
    expect(line?.questions).toEqual([
      { question: 'Que fait un clic sur un lien ?', header: 'Clic lien' },
      { question: 'Construire la WebView ?', header: 'WebView' },
    ])
  })

  it('keeps the questions of an AskUserQuestion call forwarded as stream-json', () => {
    const [line] = linesOfEvent({ type: 'assistant', message: { content: [{ type: 'tool_use', id: 'q2', name: 'AskUserQuestion', input: { questions: QUESTIONS } }] } })
    expect(line).toMatchObject({ kind: 'question', text: 'Que fait un clic sur un lien ?', toolUseId: 'q2' })
    expect(line?.questions).toHaveLength(2)
  })

  it('pairs the user reply with its question line, and adds no line of its own', () => {
    const reply = recorded({ kind: 'user_reply', toolUseId: 'q1', answers: { 'Que fait un clic sur un lien ?': { answer: 'Navigateur' }, 'Construire la WebView ?': { answer: 'Oui' } } })
    expect(linesOfEvent(reply)).toEqual([])
    const lines = feed(recorded({ kind: 'question', toolUseId: 'q1', questions: QUESTIONS }), recorded({ kind: 'text', text: 'Merci' }), reply)
    expect(lines.map((line) => line.kind)).toEqual(['question', 'text'])
    expect(lines[0]?.answers).toEqual({ 'Que fait un clic sur un lien ?': 'Navigateur', 'Construire la WebView ?': 'Oui' })
  })

  it('shows a reply whose question left the ring on a line of its own', () => {
    const lines = feed(recorded({ kind: 'user_reply', toolUseId: 'gone', answers: { 'Quel style ?': { answer: 'Pixel' } } }))
    expect(lines).toHaveLength(1)
    expect(lines[0]).toMatchObject({ kind: 'question', toolUseId: 'gone', questions: [{ question: 'Quel style ?' }], answers: { 'Quel style ?': 'Pixel' } })
  })

  it('ignores a reply without an id or answers', () => {
    expect(replyOfEvent(recorded({ kind: 'user_reply', answers: { a: { answer: 'b' } } }))).toBeNull()
    expect(replyOfEvent(recorded({ kind: 'user_reply', toolUseId: 'q' }))).toBeNull()
    expect(replyOfEvent({ type: 'result', result: 'x' })).toBeNull()
  })
})

describe('QuestionLine', () => {
  it('says how many questions wait for an answer', () => {
    renderLine(feed(recorded({ kind: 'question', toolUseId: 'q1', questions: QUESTIONS }))[0])
    expect(screen.getByRole('listitem').textContent).toBe('? 2 questions en attente de ta réponse')
  })

  it('keeps a single pending question on one line', () => {
    renderLine(feed(recorded({ kind: 'question', toolUseId: 'q1', questions: [{ question: 'Quel style ?' }] }))[0])
    expect(screen.getByRole('listitem').textContent).toBe('? Quel style ?')
  })

  it('lists every question with the answer chosen once replied', () => {
    const [line] = feed(
      recorded({ kind: 'question', toolUseId: 'q1', questions: QUESTIONS }),
      recorded({ kind: 'user_reply', toolUseId: 'q1', answers: { 'Que fait un clic sur un lien ?': { answer: 'Navigateur' }, 'Construire la WebView ?': { answer: 'Oui' } } }),
    )
    renderLine(line)
    const card = screen.getByRole('listitem', { name: 'Questions et réponses' })
    expect(within(card).getByText('? 2 questions · répondu')).toBeInTheDocument()
    expect(within(card).getByText('→ Navigateur')).toBeInTheDocument()
    expect(within(card).getByText('→ Oui')).toBeInTheDocument()
    expect(within(card).getByText('Clic lien')).toBeInTheDocument()
    expect(line ? questionSummary(line) : '').toBe('? Que fait un clic sur un lien ? → Navigateur · Construire la WebView ? → Oui')
  })

  it('shows the tool of a permission prompt, then Autorisé or Refusé', () => {
    const asked = recorded({ kind: 'question', toolUseId: 'p1', questions: PERMISSION })
    renderLine(feed(asked)[0])
    expect(screen.getByRole('listitem', { name: "Autorisation d'outil" }).textContent).toBe('Autorisation demandéeBash')
    const [allowed] = feed(asked, recorded({ kind: 'user_reply', toolUseId: 'p1', answers: { 'Allow this Claude action?': { answer: 'Allow' } } }))
    renderLine(allowed)
    expect(screen.getByText('→ Autorisé')).toHaveClass('text-ok')
    const [denied] = feed(asked, recorded({ kind: 'user_reply', toolUseId: 'p1', answers: { 'Allow this Claude action?': { answer: 'Deny' } } }))
    expect(denied ? questionSummary(denied) : '').toBe('? Autorisation · Bash → Refusé')
  })
})

describe('questions named like an object member', () => {
  it('reads no answer from the prototype', () => {
    const line: StreamLine = { id: 1, kind: 'question', text: 'constructor', questions: [{ question: 'constructor' }, { question: 'toString' }], answers: {} }
    renderLine(line)
    const card = screen.getByRole('listitem', { name: 'Questions et réponses' })
    expect(within(card).getAllByText('→ sans réponse')).toHaveLength(2)
    expect(questionSummary(line)).toBe('? constructor → — · toString → —')
  })
})
