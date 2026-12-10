import { useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate, useParams } from '@tanstack/react-router'
import { memo, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { apiPost, routes, useApiAction } from '../../api/actions'
import { useSession, useSessionActivity, useSessionCommands, useSessionPr } from '../../api/f1queries'
import type { AskQuestion, StreamLine } from '../../api/types'
import { ActionButton, FeedbackLine } from '../../components/ActionControls'
import { DictationButton } from '../../components/DictationButton'
import { appendText } from '../../components/useDictation'
import { BUTTON, BUTTON_DANGER, BUTTON_PRIMARY, INPUT } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { Markdown, renderInline } from '../issue/markdown'
import { ChatImage } from './ChatImage'
import { QuestionForm } from '../issue/SessionPanel'
import { useSessionStream } from '../issue/stream'
import { useDaemonTerminals } from '../../api/terminals'
import { TerminalPane } from './TerminalPane'
import { queryKeys } from '../../api/queries'
import { canReply, isCancellable, isFinal, isLive } from './sessionState'
import { AgentInfo, ToolLine } from './SessionDetails'
import { SessionActivityBadge, SessionPrBadge, SessionStatusPill } from './SessionStatus'
import { filterSlashCommands, insertSlashCommand, slashTokenAt } from './slashCommands'

/** The daemon relays a tool permission prompt as a one-question `pendingQuestion` (`HostedPermissionWording`), worded `Allow this <provider> action?`. */
const PERMISSION_QUESTION = /^Allow this .+ action\?$/
const ALLOW = 'Allow'
const DENY = 'Deny'
/** The longest tool description (name and JSON input) shown in a permission prompt. */
const PERMISSION_DETAIL_CHARS = 600

/** The prompt of a tool permission, with what the tool wants to do; null for an `AskUserQuestion`. */
export function permissionOf(questions: readonly AskQuestion[]): { question: string; detail: string } | null {
  const [only] = questions
  if (questions.length !== 1 || !only || !PERMISSION_QUESTION.test(only.question)) return null
  const detail = only.options?.find((option) => option.label === ALLOW)?.description ?? ''
  return { question: only.question, detail: detail.length > PERMISSION_DETAIL_CHARS ? `${detail.slice(0, PERMISSION_DETAIL_CHARS)}…` : detail }
}

export function PermissionPrompt({ sessionId, question, detail }: { sessionId: string; question: string; detail: string }) {
  const reply = useApiAction((answer: string) => apiPost(routes.sessionReply(sessionId), { answers: { [question]: { answer } } }))
  return (
    <section className="space-y-2 rounded-card border border-amber-900/60 bg-amber-950/30 p-3" aria-label="Demande d'autorisation">
      <p className="text-sm text-amber-200">L'agent demande l'autorisation d'utiliser un outil.</p>
      <pre className="max-h-32 overflow-auto whitespace-pre-wrap font-mono text-xs text-ink-soft">{detail}</pre>
      <div className="flex gap-2">
        <button type="button" className={`${BUTTON_PRIMARY} min-h-11 flex-1`} disabled={reply.feedback.pending} onClick={() => reply.run(ALLOW)}>
          Autoriser
        </button>
        <button type="button" className={`${BUTTON_DANGER} min-h-11 flex-1`} disabled={reply.feedback.pending} onClick={() => reply.run(DENY)}>
          Refuser
        </button>
      </div>
      <FeedbackLine feedback={reply.feedback} />
    </section>
  )
}

const Message = memo(function Message({ line, sessionId }: { line: StreamLine; sessionId: string }) {
  switch (line.kind) {
    case 'image':
      return (
        <li>
          <ChatImage sessionId={sessionId} path={line.text} />
        </li>
      )
    case 'user':
      return <li className="ml-auto max-w-[85%] whitespace-pre-wrap rounded-card bg-accent-soft px-3 py-2 text-ink">{renderInline(line.text)}</li>
    case 'text':
      return (
        <li className="max-w-[95%] rounded-card border border-line bg-card px-3 py-2">
          <Markdown source={line.text} />
        </li>
      )
    case 'tool':
      return line.tool ? <ToolLine line={line} tool={line.tool} /> : <li className="truncate font-mono text-xs text-accent">{`› ${line.text}`}</li>
    case 'question':
      return <li className="text-xs text-amber-300">{`? ${line.text}`}</li>
    default:
      return <li className="text-center text-xs text-ink-faint">{line.text}</li>
  }
})

/** Why the reply box is locked. */
function placeholderOf(status: string): string {
  if (status === 'starting') return 'Session en démarrage…'
  if (status === 'cancelling') return 'Annulation en cours…'
  return isFinal(status) ? 'Session terminée' : 'Session en attente'
}

/** The message bar: one row, a textarea growing up to about five lines, dictation and send as icons beside it. Enter adds a line, the button sends. */
function Composer({ sessionId, status, agent }: { sessionId: string; status: string; agent: string }) {
  const replyable = canReply(status)
  const [text, setText] = useState('')
  const box = useRef<HTMLTextAreaElement>(null)
  const [cursor, setCursor] = useState(0)
  const [active, setActive] = useState(0)
  const [closedAt, setClosedAt] = useState<number | null>(null)
  const commands = useSessionCommands(sessionId).data
  const token = replyable ? slashTokenAt(text, cursor) : null
  const matches = token && token.start !== closedAt && commands ? filterSlashCommands(commands, token.filter) : []
  const choice = matches[Math.min(active, matches.length - 1)]
  const pick = (name: string) => {
    if (!token) return
    const next = insertSlashCommand(text, token.start, cursor, name)
    setText(next.text)
    setCursor(next.cursor)
    requestAnimationFrame(() => box.current?.setSelectionRange(next.cursor, next.cursor))
  }
  const reply = useApiAction((body: { text: string }) => apiPost(routes.sessionReply(sessionId), body))
  useLayoutEffect(() => {
    const element = box.current
    if (!element) return
    element.style.height = 'auto'
    if (element.scrollHeight > 0) element.style.height = `${element.scrollHeight + element.offsetHeight - element.clientHeight}px`
  }, [text])
  return (
    <form
      className="shrink-0 space-y-1 pb-[env(safe-area-inset-bottom)]"
      onSubmit={(event) => {
        event.preventDefault()
        if (replyable && text.trim() !== '') {
          reply.run({ text: text.trim() })
          setText('')
        }
      }}
    >
      <div className="relative flex flex-wrap items-end gap-2">
        {choice ? (
          <ul role="listbox" aria-label="Commandes" className="absolute bottom-full left-0 z-10 mb-1 max-h-60 w-full overflow-auto rounded-card border border-line bg-card py-1 shadow-lg">
            {matches.map((m, i) => (
              <li
                key={`${m.kind}:${m.name}`}
                role="option"
                aria-selected={m === choice}
                className={`flex min-h-11 cursor-pointer items-center gap-2 px-3 text-sm ${m === choice ? 'bg-accent-soft' : ''}`}
                onMouseDown={(event) => {
                  event.preventDefault()
                  setActive(i)
                  pick(m.name)
                }}
              >
                <span className="shrink-0 font-mono text-ink">{`/${m.name}`}</span>
                <span className="shrink-0 rounded bg-line px-1 text-xs text-ink-soft">{m.kind === 'command' ? 'cmd' : m.kind}</span>
                {m.description ? <span className="min-w-0 truncate text-xs text-ink-faint">{m.description}</span> : null}
              </li>
            ))}
          </ul>
        ) : null}
        <textarea
          ref={box}
          aria-label={`Message à ${agent}`}
          className={`${INPUT} max-h-[8.5rem] min-h-11 min-w-0 flex-1 basis-0 resize-none text-base!`}
          rows={1}
          disabled={!replyable}
          placeholder={replyable ? 'Votre message…' : placeholderOf(status)}
          value={text}
          onChange={(event) => {
            setText(event.target.value)
            setCursor(event.target.selectionStart)
            setActive(0)
            setClosedAt(null)
          }}
          onSelect={(event) => setCursor(event.currentTarget.selectionStart)}
          onKeyDown={(event) => {
            if (!choice) return
            if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
              event.preventDefault()
              setActive((Math.min(active, matches.length - 1) + (event.key === 'ArrowDown' ? 1 : matches.length - 1)) % matches.length)
            } else if (event.key === 'Enter' || event.key === 'Tab') {
              event.preventDefault()
              pick(choice.name)
            } else if (event.key === 'Escape' && token) {
              event.preventDefault()
              setClosedAt(token.start)
            }
          }}
        />
        {replyable ? <DictationButton onAppend={(t) => setText((v) => appendText(v, t))} /> : null}
        <button
          type="submit"
          aria-label="Envoyer"
          title="Envoyer"
          className={`${BUTTON_PRIMARY} size-11 shrink-0 px-0`}
          disabled={!replyable || text.trim() === '' || reply.feedback.pending}
        >
          <Icon name="arrowUp" size={20} />
        </button>
      </div>
      <FeedbackLine feedback={reply.feedback} />
    </form>
  )
}

/** How far from the bottom the list still follows new messages. */
const FOLLOW_SLACK_PX = 80

/** A reusable live conversation view (used both on `/sessions/$id` and in the multi-pane `/sessions` workspace). */
export function SessionConversation({
  id,
  compact = false,
  onClose,
  onSwitchSession,
}: {
  id: string
  compact?: boolean
  onClose?: () => void
  onSwitchSession?: (nextId: string) => void
}) {
  const navigate = useNavigate()
  const [queued, setQueued] = useState(false)
  const resume = useApiAction(() =>
    apiPost<{ id: string; status: string }>(routes.sessionResume(id), { origin: { kind: 'studio-chat' }, autoClose: false }).then((next) => {
      if (next.status === 'queued') setQueued(true)
      else if (onSwitchSession) onSwitchSession(next.id)
      else return navigate({ to: '/sessions/$id', params: { id: next.id } })
    }),
  )
  const queryClient = useQueryClient()
  const cancel = useApiAction(() => apiPost(routes.sessionCancel(id)).then(() => queryClient.invalidateQueries({ queryKey: queryKeys.sessions })))
  const interrupt = useApiAction(() => apiPost(routes.sessionInterrupt(id)))
  const info = useSession(id)
  const pr = useSessionPr(id).data
  const session = info.data
  const activity = useSessionActivity(id, isLive(session?.status))
  const [now, setNow] = useState(0)
  const hasActivity = (activity.data?.total ?? 0) > 0
  useEffect(() => {
    if (!hasActivity) return
    const tick = () => setNow(Date.now())
    tick()
    const timer = window.setInterval(tick, 1000)
    return () => window.clearInterval(timer)
  }, [hasActivity])
  const stream = useSessionStream(id, session !== undefined)
  const list = useRef<HTMLDivElement>(null)
  const following = useRef(true)
  useEffect(() => {
    const element = list.current
    if (element && following.current) element.scrollTop = element.scrollHeight
  }, [stream.lines])
  if (info.isError) return <EmptyState icon="alert" title="Session introuvable." hint={info.error.message} />
  if (session === undefined) return <p className="text-ink-faint">Chargement…</p>
  const questions = session.pendingQuestion?.questions
  const permission = questions ? permissionOf(questions) : null
  const plan = stream.lines.findLast((line) => line.todos)?.todos
  const lastKind = stream.lines.at(-1)?.kind
  const agent = session.provider || 'Claude'
  const busy = canReply(session.status) && !questions && lastKind !== 'result' && lastKind !== 'done'
  const iconButton = `${BUTTON} shrink-0 px-0 ${compact ? 'size-9' : 'size-11'}`
  return (
    <div className={compact ? 'flex h-full min-h-0 flex-col gap-2 rounded-card border border-line bg-card p-3' : 'mx-auto flex h-full min-h-0 w-full max-w-3xl flex-1 flex-col gap-2'}>
      <header className="flex shrink-0 flex-wrap items-center gap-2">
        {compact ? null : (
          <Link to="/sessions" className={`${BUTTON} size-11 shrink-0 px-0`} aria-label="Retour aux sessions">
            <Icon name="chevronLeft" size={16} />
          </Link>
        )}
        <h1 className="min-w-0 flex-1 truncate text-base font-semibold text-ink">{session.title || session.id}</h1>
        <SessionActivityBadge activity={activity.data} now={now} />
        {pr ? <SessionPrBadge pr={pr} /> : null}
        <SessionStatusPill status={session.status} />
        {busy ? (
          <button type="button" className={iconButton} aria-label="Interrompre" title="Interrompre" disabled={interrupt.feedback.pending} onClick={() => interrupt.run()}>
            <Icon name="pause" size={compact ? 16 : 20} />
          </button>
        ) : null}
        {!isLive(session.status) && session.origin?.kind === 'studio-chat' ? (
          <button type="button" className={iconButton} aria-label="Reprendre" title="Reprendre" disabled={resume.feedback.pending} onClick={() => resume.run()}>
            <Icon name="play" size={compact ? 16 : 20} />
          </button>
        ) : null}
        {isCancellable(session.status) ? (
          <ActionButton
            iconOnly
            icon="power"
            label="Terminer"
            tone="danger"
            confirm="Terminer cette session ?"
            disabled={cancel.feedback.pending || session.status === 'cancelling'}
            onRun={() => cancel.run()}
          />
        ) : null}
        {onClose ? (
          <button type="button" className={`${BUTTON} size-8 shrink-0 px-0`} aria-label="Fermer le panneau de session" onClick={onClose}>
            <Icon name="x" size={14} />
          </button>
        ) : null}
      </header>
      <AgentInfo session={session} stream={stream} />
      {session.workspace?.kind === 'path' ? (
        <p className="shrink-0 truncate text-xs text-ink-faint" title={session.workspace.path}>
          Worktree{session.workspace.branch ? ` ${session.workspace.branch}` : ''} : {session.workspace.path}
        </p>
      ) : null}
      {plan ? (
        <details open className="shrink-0 rounded-card border border-line bg-card px-3 py-2" aria-label="Plan">
          <summary className="min-h-6 cursor-pointer text-xs font-medium text-ink-muted">
            Plan ({plan.filter((todo) => todo.status === 'completed').length}/{plan.length})
          </summary>
          <ul className="mt-1 max-h-32 space-y-0.5 overflow-auto text-xs text-ink-soft">
            {plan.map((todo, index) => (
              <li key={index} className={todo.status === 'completed' ? 'text-ink-faint line-through' : ''}>
                {todo.status === 'completed' ? '☑' : todo.status === 'in_progress' ? '▶' : '☐'} {todo.content}
              </li>
            ))}
          </ul>
        </details>
      ) : null}
      <div
        ref={list}
        role="log"
        aria-label="Conversation"
        className="min-h-0 flex-1 overflow-auto"
        onScroll={(event) => {
          const element = event.currentTarget
          following.current = element.scrollHeight - element.scrollTop - element.clientHeight <= FOLLOW_SLACK_PX
        }}
      >
        <ol className="flex flex-col gap-2">
          {session.prompt ? <Message line={{ id: -1, kind: 'user', text: session.prompt }} sessionId={id} /> : null}
          {stream.lines.map((line) => (
            <Message key={line.id} line={line} sessionId={id} />
          ))}
        </ol>
        {stream.status === 'unavailable' ? <p className="mt-2 text-xs text-ink-faint">Flux indisponible.</p> : null}
        {busy ? (
          <p className="mt-2 text-xs text-ink-faint" role="status">
            {agent} travaille…
          </p>
        ) : null}
      </div>
      {permission ? (
        <PermissionPrompt sessionId={id} question={permission.question} detail={permission.detail} />
      ) : questions ? (
        <QuestionForm sessionId={id} questions={questions} />
      ) : null}
      {queued ? <p className="shrink-0 text-xs text-ink-faint" role="status">Projet occupé : reprise mise en file d'attente.</p> : null}
      <FeedbackLine feedback={resume.feedback} />
      <FeedbackLine feedback={cancel.feedback} />
      <FeedbackLine feedback={interrupt.feedback} />
      <Composer sessionId={id} status={session.status} agent={agent} />
    </div>
  )
}

/** A session as a conversation: its prompt, the replayed then live stream, the pending prompt and the reply box. */
export default function SessionPage() {
  const { id = '' } = useParams({ strict: false })
  if (id.startsWith(TERMINAL_PREFIX)) return <TerminalPage id={id.slice(TERMINAL_PREFIX.length)} />
  return <SessionConversation id={id} />
}

/** Workspace ids of daemon terminals (sessions started from the PC) carry this prefix. */
const TERMINAL_PREFIX = 'term:'

/** A daemon terminal on its own page: the phone opens a PC session full screen, like a conversation. */
function TerminalPage({ id }: { id: string }) {
  const navigate = useNavigate()
  const terminals = useDaemonTerminals()
  const terminal = terminals.data?.find((t) => t.id === id)
  if (!terminal) {
    if (terminals.isPending) return <p className="text-ink-faint">Chargement…</p>
    return (
      <div className="space-y-3">
        <EmptyState icon="sparkles" title="Terminal introuvable ou arrêté." hint={terminals.isError ? terminals.error.message : id} />
        <Link to="/sessions" className={`${BUTTON} min-h-11 w-full`}>
          Retour aux sessions
        </Link>
      </div>
    )
  }
  return <TerminalPane terminal={terminal} onClose={() => void navigate({ to: '/sessions' })} />
}
