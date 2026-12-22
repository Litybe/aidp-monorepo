import { TextInput } from '../../components/ui/Fields'
import { Button } from '../../components/ui/Button'
import { useEffect, useRef, useState } from 'react'
import { apiPost } from '../../api/http'
import { routes, useApiAction } from '../../api/actions'
import { useRunDetail, useSession } from '../../api/f1queries'
import type { FlowRun, SessionInfo } from '../../api/types'
import { FeedbackLine } from '../../components/ActionControls'
import { Pill } from '../../components/ui/Pill'
import { elapsedLabel, formatDateTime } from '../../lib/format'
import { useTicker } from '../../realtime/context'
import { agoLabel, LIVENESS_LABEL, LIVENESS_TONE, livenessOf, type Liveness } from './liveness'
import { questionSummary } from '../sessions/QuestionLine'
import { isLive } from '../sessions/sessionState'
import { QuestionForm } from './SessionPanel'
import { type StreamState, useSessionStream } from './stream'

export interface SessionRef {
  id: string
  /** Step that started it (`<step>:<iteration>:start_pipeline`). */
  step: string
  iteration: number
}

/** Sessions of the flow run, the current step's first, then the newest. */
export function sessionRefs(flow: FlowRun): SessionRef[] {
  const seen = new Set<string>()
  const refs: SessionRef[] = []
  for (const [effect, id] of Object.entries(flow.sessions ?? {})) {
    if (seen.has(id)) continue
    seen.add(id)
    const [step = effect, iteration = '1'] = effect.split(':')
    refs.push({ id, step, iteration: Number(iteration) || 1 })
  }
  refs.reverse()
  const current = flow.current ?? null
  return refs.sort((a, b) => Number(b.step === current) - Number(a.step === current))
}

export interface Activity {
  info: SessionInfo | undefined
  unavailable: boolean
  stream: StreamState
  awaitingReply: boolean
}

/** Native run id (`YYYYMMDD-HHMMSS-xxxx`), as stored in `flow.sessions`: not a session id. */
const RUN_ID = /^\d{8}-\d{6}-[0-9a-f]{4}$/

/** `flow.sessions` holds run ids for native pipelines: resolves them to the newest session of the run (null while unknown). */
export function useResolvedSessionId(id: string | null): string | null {
  const isRun = id !== null && RUN_ID.test(id)
  const run = useRunDetail(id ?? '', isRun)
  if (!isRun) return id
  return (run.data?.stages ?? []).flatMap((stage) => stage.sessionIds ?? []).at(-1) ?? null
}

/** Session record + SSE stream of one session. The stream opens only while the session runs (or when `forceStream`). */
export function useSessionActivity(refId: string | null, forceStream = false): Activity {
  const sessionId = useResolvedSessionId(refId)
  const query = useSession(sessionId)
  const running = isLive(query.data?.status)
  const stream = useSessionStream(sessionId, query.data !== undefined && (running || forceStream))
  const awaitingReply = Boolean(query.data?.pendingQuestion) || query.data?.status === 'waiting_user' || (running && stream.lastKind === 'question')
  return { info: query.data, unavailable: query.isError, stream, awaitingReply }
}

/** Liveness, re-evaluated each second but re-rendering only when the state flips. */
export function useLiveness(activity: Activity): Liveness {
  return useTicker((now) =>
    livenessOf({
      status: activity.info?.status,
      awaitingReply: activity.awaitingReply,
      lastEventAt: activity.stream.lastEventAt,
      startedAt: activity.info?.startedAt,
      now,
    }),
  )
}

export function LivenessChip({ liveness }: { liveness: Liveness }) {
  return (
    <Pill tone={LIVENESS_TONE[liveness]} dot title="Activité de l'agent">
      {LIVENESS_LABEL[liveness]}
    </Pill>
  )
}

/** Header chip of the session the flow is on; nothing when the daemon has no such session. */
export function HeaderLiveness({ activity }: { activity: Activity }) {
  const liveness = useLiveness(activity)
  if (activity.info === undefined) return null
  return <LivenessChip liveness={liveness} />
}

/** Pixels from the bottom within which the feed counts as « following ». */
const FOLLOW_SLACK_PX = 24

const LINE_STYLE = {
  user: 'text-ink-soft',
  text: 'text-ink',
  tool: 'text-accent',
  question: 'text-accent',
  result: 'text-ok',
  done: 'text-ink-faint',
  image: 'text-ink-faint',
  review: 'text-ink-faint',
} as const

function FeedLine({ line }: { line: StreamState['lines'][number] }) {
  const text = line.kind === 'tool' ? `› ${line.text}` : line.kind === 'question' ? questionSummary(line) : line.text
  return (
    <li className={`truncate ${line.isError ? 'text-err' : LINE_STYLE[line.kind]}`} title={text}>
      {text}
    </li>
  )
}

function Feed({ lines }: { lines: StreamState['lines'] }) {
  const box = useRef<HTMLOListElement>(null)
  const [paused, setPaused] = useState(false)
  useEffect(() => {
    const element = box.current
    if (element && !paused) element.scrollTop = element.scrollHeight
  }, [lines, paused])
  return (
    <div className="space-y-1">
      <ol
        ref={box}
        className="max-h-72 overflow-auto rounded-md border border-line bg-canvas p-2 font-mono text-xs"
        aria-label="Flux de la session"
        data-testid="feed"
        onScroll={(event) => {
          const element = event.currentTarget
          setPaused(element.scrollHeight - element.scrollTop - element.clientHeight > FOLLOW_SLACK_PX)
        }}
      >
        {lines.length === 0 ? <li className="text-ink-faint">Aucune activité reçue.</li> : null}
        {lines.map((line) => (
          <FeedLine key={line.id} line={line} />
        ))}
      </ol>
      {paused ? (
        <Button variant="bare" className="text-xs text-accent hover:underline" onClick={() => setPaused(false)}>
          Défilement en pause : reprendre le suivi
        </Button>
      ) : null}
    </div>
  )
}

function Ago({ at }: { at: number | null }) {
  const label = useTicker((now) => agoLabel(at, now))
  return <>{`dernière activité : ${label}`}</>
}

function Elapsed({ info }: { info: SessionInfo }) {
  const live = useTicker((now) => elapsedLabel(info.startedAt, info.endedAt, now))
  return <>{live}</>
}

/** Free-text reply to a running session whose last event is a question the record does not carry. */
function ReplyBox({ sessionId }: { sessionId: string }) {
  const [text, setText] = useState('')
  const reply = useApiAction((body: unknown) => apiPost(routes.sessionReply(sessionId), body))
  return (
    <form
      className="flex flex-wrap items-center gap-2 rounded-card border border-accent/50 bg-accent-soft p-3"
      onSubmit={(event) => {
        event.preventDefault()
        if (text.trim() !== '') {
          reply.run({ text: text.trim() })
          setText('')
        }
      }}
    >
      <TextInput
        aria-label="Réponse à l'agent"
        className="min-w-0 flex-1 py-1 text-xs"
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
      <Button type="submit" variant="soft" disabled={text.trim() === '' || reply.feedback.pending}>
        Répondre
      </Button>
      <FeedbackLine feedback={reply.feedback} doneLabel="Réponse envoyée" />
    </form>
  )
}

export function SessionCard({ session, activity, current }: { session: SessionRef; activity: Activity; current: boolean }) {
  const { info, stream } = activity
  const liveness = useLiveness(activity)
  return (
    <section className="space-y-2 rounded-card border border-line bg-card p-3" aria-label={`Session ${session.step}`}>
      <header className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h3 className="font-mono text-sm text-ink">{session.step}</h3>
        {session.iteration > 1 ? <span className="text-xs text-ink-muted">{`itération ${session.iteration}`}</span> : null}
        {info?.templateId ? <span className="text-xs text-ink-faint">{info.templateId}</span> : null}
        {current ? <span className="rounded bg-raised px-1.5 text-xs text-ink-soft">étape courante</span> : null}
        <LivenessChip liveness={liveness} />
      </header>
      {info ? (
        <dl className="flex flex-wrap gap-x-4 gap-y-0.5 text-xs text-ink-muted">
          <div>{info.model ? `modèle ${info.model}` : 'modèle par défaut'}</div>
          <div>{`statut ${info.status}`}</div>
          {info.startedAt ? <div>{`début ${formatDateTime(info.startedAt)}`}</div> : null}
          <div>
            durée <Elapsed info={info} />
          </div>
          {isLive(info.status) ? (
            <div>
              <Ago at={stream.lastEventAt} />
            </div>
          ) : null}
        </dl>
      ) : null}
      {activity.unavailable ? <p className="text-xs text-ink-faint">Session indisponible (run natif ou route absente).</p> : null}
      {info?.pendingQuestion ? (
        <QuestionForm key={info.pendingQuestion.toolUseId} sessionId={info.id} toolUseId={info.pendingQuestion.toolUseId} questions={info.pendingQuestion.questions} />
      ) : activity.awaitingReply ? (
        <ReplyBox sessionId={info?.id ?? session.id} />
      ) : null}
      {stream.status === 'unavailable' ? <p className="text-xs text-ink-faint">Flux indisponible.</p> : null}
      {info && stream.status !== 'idle' ? <Feed lines={stream.lines} /> : null}
    </section>
  )
}

/** « Activité » tab: one card per session of the flow run, the current step first. */
export function ActivityTab({
  flow,
  currentId,
  currentActivity,
}: {
  flow: FlowRun
  currentId: string | null
  currentActivity: Activity
}) {
  const refs = sessionRefs(flow)
  if (refs.length === 0) return <p className="text-sm text-ink-faint">Aucune session pour ce flow.</p>
  return (
    <div className="space-y-3">
      {refs.map((session, index) =>
        session.id === currentId ? (
          <SessionCard key={session.id} session={session} activity={currentActivity} current />
        ) : (
          <OtherSession key={session.id} session={session} open={index === 0} />
        ),
      )}
    </div>
  )
}

function OtherSession({ session, open }: { session: SessionRef; open: boolean }) {
  const activity = useSessionActivity(session.id, open)
  return <SessionCard session={session} activity={activity} current={false} />
}
