import { useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate, useParams } from '@tanstack/react-router'
import { Fragment, memo, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { apiPost, routes, useApiAction } from '../../api/actions'
import { f1Keys, useLaunchDefaults, useSession, useSessionActivity, useSessionChanges, useSessionCheckpoints, useSessionCommands, useSessionGit } from '../../api/f1queries'
import type { ForkSessionResponse } from '../../api/generated/ForkSessionResponse'
import type { RewindMode } from '../../api/generated/RewindMode'
import type { RewindResponse } from '../../api/generated/RewindResponse'
import type { SessionCheckpoint } from '../../api/generated/SessionCheckpoint'
import type { SessionCheckpointsResponse } from '../../api/generated/SessionCheckpointsResponse'
import type { SetModeResponse } from '../../api/generated/SetModeResponse'
import type { AskQuestion, SessionInfo, StreamLine, ToolCall } from '../../api/types'
import { ActionButton, FeedbackLine } from '../../components/ActionControls'
import { Modal } from '../../components/run/Modal'
import { IN_APP_BROWSER_SCOPE, isApk, setInAppBrowser } from '../../desk/native'
import { BUTTON, BUTTON_PRIMARY, SBTN_ICON, SBTN_PRIMARY, SBTN_SECONDARY } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { isLocalPath, Markdown, OpenLocalFileContext, RunCommandContext, SessionBrowserContext, SessionIdContext, type SessionBrowser } from '../issue/markdown'
import { localViewUrl } from './localView'
import { SessionCwdContext } from './UnityChatCard'
import { termAvailable } from '../terminals/deskTerm'
import { runInSessionShell } from './sessionShell'
import { ChatImage } from './ChatImage'
import { QuestionForm } from '../issue/SessionPanel'
import { groupByParent, imagesByTool, useSessionStream } from '../issue/stream'
import { ModelEffortPicker } from './ModelEffortPicker'
import { useDaemonTerminals } from '../../api/terminals'
import { SessionTerminal } from './SessionTerminal'
import { canReply, isCancellable, isFinal, isLive } from './sessionState'
import { AgentId, AgentInfo, SubAgentLine, ToolGroup, ToolLine } from './SessionDetails'
import { isReadOnlyTool } from './toolView'
import { setHideCodeDiffs, setHideToolProgress, useUiPrefs } from '../../api/uiPrefs'
import { copyOrTell } from '../../lib/clipboard'
import { useIsMobile, useIsWidePanel } from '../../lib/media'
import { SessionMobileHeader } from './SessionMobileHeader'
import { SessionSidePanel, SidePanelToggle, useSidePanelOpen, type PanelTab } from './SessionSidePanel'
import { backgroundRows, BackgroundPanel, runningSubagentRows, subagentRows, SubagentsStatusPanel, useSubagentControls } from './SubagentsStatusPanel'
import { SessionStateLabel } from './SessionStatus'
import { RenameSessionButton, SessionTitleInput, useRenameSession } from './SessionTitleEditor'
import { SessionTray } from './SessionTray'
import { endQuestion, isResumable, isRunByWorkflow, isWorkflowSession, sessionTitle } from './sessionList'
import { WorkflowBar } from './WorkflowBar'
import { showToast } from '../../lib/toast'
import { Composer } from './Composer'
import { filePayload, imagePayload, isImageFile, textWithFiles, textWithLinks, withPending, type ComposerMessage, type Pending } from './composerFiles'
import { providerName } from '../../lib/providerLabel'
import { ALLOW, isPermissionQuestion } from './permission'
import { QuestionLine } from './QuestionLine'
import { ChatErrorLine, UserBubble } from './ChatCard'
import { CHAT_INSERT_EVENT } from './InlinePreview'
import { PermissionPrompt } from './PermissionPrompt'

/** The longest tool description (name and JSON input) a permission prompt reads; the prompt folds what is long. */
const PERMISSION_DETAIL_CHARS = 64_000
/** First message of a chat that takes up an ended workflow session: without it the agent would go on with its step. */
const TAKE_UP_PROMPT = "L'utilisateur reprend cette session à la main. Ne relance aucun travail : résume en quelques lignes où tu en es et ce qui bloque, puis attends sa consigne."
/** How long a sent message stays shown before the daemon echoes it; after that it is dropped. */
const PENDING_GRACE_MS = 15_000

/** The prompt of a tool permission, with what the tool wants to do; null for an `AskUserQuestion`. */
export function permissionOf(questions: readonly AskQuestion[]): { question: string; detail: string } | null {
  const [only] = questions
  if (questions.length !== 1 || !only || !isPermissionQuestion(only.question)) return null
  const detail = only.options?.find((option) => option.label === ALLOW)?.description ?? ''
  return { question: only.question, detail: detail.length > PERMISSION_DETAIL_CHARS ? `${detail.slice(0, PERMISSION_DETAIL_CHARS)}…` : detail }
}

/** The conversation column: 1100 px at most, centred. */
const COLUMN = 'mx-auto w-full max-w-[1100px] px-4 max-md:px-3 min-[900px]:px-5'

/** What the feed shows: one line, or a run of two or more plain tool calls folded together. */
type Block = { type: 'line'; line: StreamLine } | { type: 'tools'; items: { line: StreamLine; tool: ToolCall }[] }

/** Plain tool calls of the main agent (no sub-agent, no call made by a sub-agent) that follow each other are folded. */
function groupable(line: StreamLine): line is StreamLine & { tool: ToolCall } {
  return line.kind === 'tool' && line.tool !== undefined && line.tool.role !== 'agent' && !line.parent
}

const isQuietRead = (line: StreamLine): boolean => line.kind === 'tool' && line.tool?.role === 'tool' && isReadOnlyTool(line.tool.name) && !!line.tool.result && !line.tool.result.isError

export function blocksOf(lines: readonly StreamLine[]): Block[] {
  const blocks: Block[] = []
  let run: { line: StreamLine; tool: ToolCall }[] = []
  const flush = () => {
    if (run.length === 1 && run[0]) blocks.push({ type: 'line', line: run[0].line })
    else if (run.length > 1) blocks.push({ type: 'tools', items: run })
    run = []
  }
  for (const line of lines) {
    if (groupable(line)) run.push({ line, tool: line.tool })
    else {
      flush()
      blocks.push({ type: 'line', line })
    }
  }
  flush()
  return blocks
}

const firstLine = (block: Block): StreamLine | undefined => (block.type === 'line' ? block.line : block.items[0]?.line)

const Message = memo(function Message({ line, sessionId, agent, kids, streaming = false, toolImages }: { line: StreamLine; sessionId: string; agent: string; kids?: StreamLine[] | undefined; streaming?: boolean; toolImages?: ReadonlyMap<string, string[]> | undefined }) {
  switch (line.kind) {
    case 'image':
      return (
        <li>
          {line.text.startsWith('data:') ? <img src={line.text} alt="image jointe" className="max-h-64 max-w-64 rounded-card border border-line bg-card p-1 object-contain" /> : <ChatImage sessionId={sessionId} path={line.text} />}
        </li>
      )
    case 'review':
      return (
        <li className="flex items-center gap-2 text-xs" aria-label="Self-improvement review">
          <Icon name="bulb" size={13} className="shrink-0 text-[#d9a441]" />
          <span className="shrink-0 font-medium text-transparent bg-clip-text" style={{ backgroundImage: 'linear-gradient(90deg, #d9a441, #a78bfa)' }}>
            Self-improvement review
          </span>
          <span className="min-w-0 truncate text-ink-faint" title={line.text}>
            {line.text}
          </span>
        </li>
      )
    case 'user':
      return <UserBubble text={line.text} />
    case 'text':
      return (
        <li className="max-w-[76ch]">
          <Markdown source={line.text} chat streaming={streaming} />
        </li>
      )
    case 'tool':
      if (line.tool?.role === 'agent') {
        return (
          <SubAgentLine line={line} tool={line.tool} agent={agent} sessionId={sessionId}>
            {kids?.length ? kids.map((kid) => <Message key={kid.id} line={kid} sessionId={sessionId} agent={agent} />) : null}
          </SubAgentLine>
        )
      }
      return line.tool ? <ToolLine line={line} tool={line.tool} sessionId={sessionId} images={line.tool.id ? toolImages?.get(line.tool.id) : undefined} /> : <li className="truncate font-mono text-xs text-ink-muted">{`› ${line.text}`}</li>
    case 'question':
      return <QuestionLine line={line} />
    default:
      return line.isError ? <ChatErrorLine text={line.text} /> : <li className="text-center text-xs text-ink-faint">{line.text}</li>
  }
})

/** Who speaks, at the first line after the user: the agent id in the pixel font, and its model. */
function Speaker({ agent, model }: { agent: string; model: string | null }) {
  return (
    <li className="flex items-baseline gap-2 leading-4">
      <AgentId id={agent} />
      {model ? <span className="text-[11px] text-ink-faint">{model}</span> : null}
    </li>
  )
}

/** Why the reply box is locked. */
function placeholderOf(status: string): string {
  if (status === 'starting') return 'Session en démarrage…'
  if (status === 'cancelling') return 'Annulation en cours…'
  return isFinal(status) ? 'Session terminée' : 'Session en attente'
}

function extractProposedPlan(lines: readonly StreamLine[], isPlanMode: boolean): string | null {
  for (let i = lines.length - 1; i >= 0; i--) {
    const line = lines[i]
    if (line?.kind === 'tool' && line.tool?.name === 'ExitPlanMode') {
      const input = line.tool.input as { plan?: unknown } | undefined
      if (typeof input?.plan === 'string' && input.plan.trim() !== '') return input.plan
    }
  }
  if (!isPlanMode) return null
  for (let i = lines.length - 1; i >= 0; i--) {
    const line = lines[i]
    if (line?.kind === 'text' && line.text.trim() !== '') return line.text
  }
  return null
}

/** The message bar of a session: its model and effort, `/compact`, and replies with their attachments. */
function SessionComposer({ sessionId, status, locked, fixedModel, agent, model, effort, busy, onStop, onSwitchSession, onPending, onSettled }: { sessionId: string; status: string; locked: boolean; fixedModel: boolean; agent: string; model: string | null; effort: string | null; busy: boolean; onStop: () => void; onSwitchSession?: ((nextId: string) => void) | undefined; onPending: (entry: Omit<Pending, 'base'>) => void; onSettled: (id: number) => void }) {
  const navigate = useNavigate()
  const replyable = canReply(status) && !locked
  const mobile = useIsMobile()
  const commands = useSessionCommands(sessionId).data
  const canCompact = Boolean(commands?.some((c) => c.kind === 'command' && c.name === 'compact'))
  const reply = useApiAction((body: { text: string }) => apiPost(routes.sessionReply(sessionId), body))
  // `agent` is the display name (`Hermes`); the daemon matches provider ids exactly (`hermes`).
  const defaults = useLaunchDefaults(agent.toLowerCase()).data
  const modelChoices = defaults?.models ?? []
  const currentChoice = modelChoices.find((choice) => choice.id === model)
  const effortChoices = currentChoice?.efforts ?? modelChoices[0]?.efforts ?? []
  const wantedEffort = effort ?? currentChoice?.defaultEffort ?? ''
  const shownEffort = effortChoices.includes(wantedEffort) ? wantedEffort : ''
  const changeModel = (patch: { model?: string; effort?: string }) => {
    apiPost<{ sessionId?: string }>(routes.sessionModel(sessionId), patch)
      .then((res) => {
        if (res.sessionId && res.sessionId !== sessionId) {
          if (onSwitchSession) onSwitchSession(res.sessionId)
          else return navigate({ to: '/sessions/$id', params: { id: res.sessionId } })
        }
      })
      .catch((error: unknown) => showToast(`Changement de modèle impossible : ${error instanceof Error ? error.message : String(error)}`))
  }
  const nextId = useRef(1)
  const send = async ({ text, files, links }: ComposerMessage) => {
    const images = files.filter((item) => isImageFile(item.file))
    const others = files.filter((item) => !isImageFile(item.file))
    const id = nextId.current++
    // Shown at once; the daemon's own `user_message` replaces it.
    onPending({ id, text: textWithLinks(textWithFiles(text, others.map((item) => `📎 ${item.file.name}`)), links), images: images.flatMap((item) => (item.preview ? [item.preview] : [])) })
    try {
      const paths: string[] = []
      for (const item of others) {
        const saved = await apiPost<{ path: string }>(routes.sessionUpload(sessionId), await filePayload(item))
        paths.push(saved.path)
      }
      const attachments = await Promise.all(images.map(imagePayload))
      await apiPost(routes.sessionReply(sessionId), { text: textWithLinks(textWithFiles(text, paths), links), ...(attachments.length ? { attachments } : {}) })
      window.setTimeout(() => onSettled(id), PENDING_GRACE_MS)
    } catch (error) {
      onSettled(id)
      showToast(`Envoi impossible : ${error instanceof Error ? error.message : String(error)}`)
      throw error
    }
  }
  const writePlaceholder = busy ? (mobile ? 'Ajouter une consigne…' : 'Ajouter une consigne : elle sera mise en file d’attente') : mobile ? 'Écrire un message…' : 'Écrire un message, / pour les commandes'
  return (
    <>
      <Composer
        draftKey={sessionId}
        label={`Message à ${agent}`}
        placeholder={replyable ? writePlaceholder : locked && canReply(status) ? 'Prends la main pour écrire à l’agent' : placeholderOf(status)}
        disabled={!replyable}
        commands={commands}
        filesOwner={`/sessions/${encodeURIComponent(sessionId)}`}
        busy={busy}
        onStop={onStop}
        onSend={send}
        controls={
          modelChoices.length > 0 ? (
              <div className="min-w-0 max-md:mr-auto">
              <ModelEffortPicker
                choices={modelChoices}
                modelId={currentChoice ? currentChoice.id : null}
                fallbackLabel={model ?? 'Modèle par défaut'}
                efforts={effortChoices}
                effort={shownEffort}
                disabled={!replyable || fixedModel}
                onChangeModel={(id) => changeModel({ model: id })}
                onChangeEffort={(level) => changeModel({ effort: level })}
              />
              </div>
          ) : null
        }
        footer={
          <div className={`flex flex-wrap items-center gap-1 border-t border-line px-2 py-1 ${mobile && !(replyable && canCompact) && !(model && !currentChoice) ? 'hidden' : ''}`}>
            <span className="flex min-w-0 items-center gap-2 px-1 text-xs text-ink-muted">
              {model && !currentChoice ? <span className="truncate">{model}</span> : null}
            </span>
            {replyable && canCompact ? (
              <button
                type="button"
                className={`${SBTN_SECONDARY} h-6 px-2 font-mono text-[11px] pointer-coarse:h-11`}
                title="Compacter le contexte de la session"
                disabled={reply.feedback.pending}
                onClick={() => reply.run({ text: '/compact' })}
              >
                /compact
              </button>
            ) : null}
            <span className="ml-auto flex items-center gap-3 pr-2 text-[11px] text-ink-faint @max-[56rem]:hidden pointer-coarse:hidden">
              <span><kbd>⏎</kbd> envoyer</span>
              <span><kbd>⇧⏎</kbd> ligne</span>
              <span><kbd>/</kbd> commandes</span>
              <span><kbd>@</kbd> fichiers</span>
            </span>
          </div>
        }
      />
      <FeedbackLine feedback={reply.feedback} />
    </>
  )
}

function RewindModal({
  sessionId,
  checkpoint,
  info,
  onClose,
  onDone,
}: {
  sessionId: string
  checkpoint: SessionCheckpoint
  info: SessionCheckpointsResponse
  onClose: () => void
  onDone: (res: RewindResponse) => void
}) {
  const [mode, setMode] = useState<RewindMode>('code_only')
  const rewind = useApiAction((selected: RewindMode) =>
    apiPost<RewindResponse>(routes.sessionRewind(sessionId), { turn: checkpoint.turn, mode: selected }).then(onDone),
  )
  return (
    <Modal title={`Rembobiner au tour ${checkpoint.turn}`} onClose={onClose}>
      <div className="space-y-3 text-sm text-ink">
        <p className="text-xs text-ink-muted">
          Checkpoint <code className="font-mono text-ink">{checkpoint.sha.slice(0, 7)}</code> — {checkpoint.label}
        </p>
        <fieldset className="space-y-2">
          <legend className="text-xs font-medium text-ink-muted">Portée du rewind</legend>
          <label className="flex min-h-11 cursor-pointer items-start gap-2 rounded-sm border border-line bg-canvas p-2">
            <input type="radio" name="rewindMode" checked={mode === 'code_only'} onChange={() => setMode('code_only')} className="mt-1" />
            <span>
              <span className="block font-medium">Code seul</span>
              <span className="block text-xs text-ink-faint">Restaure les fichiers du worktree sans modifier la conversation.</span>
            </span>
          </label>
          <label
            className={`flex min-h-11 items-start gap-2 rounded-sm border border-line bg-canvas p-2 ${info.providerSupportsConversationRewind ? 'cursor-pointer' : 'cursor-not-allowed opacity-60'}`}
            title={info.providerSupportsConversationRewind ? undefined : 'Ce fournisseur ne supporte pas le retour conversationnel à un tour antérieur.'}
          >
            <input
              type="radio"
              name="rewindMode"
              disabled={!info.providerSupportsConversationRewind}
              checked={mode === 'code_and_conversation'}
              onChange={() => setMode('code_and_conversation')}
              className="mt-1"
            />
            <span>
              <span className="block font-medium">Code + conversation</span>
              <span className="block text-xs text-ink-faint">
                {info.providerSupportsConversationRewind
                  ? 'Restaure le worktree et ouvre une session Claude reprise (--resume, historique complet conservé).'
                  : 'Conversation non rembobinée : ce fournisseur ne supporte pas la reprise à un tour.'}
              </span>
            </span>
          </label>
        </fieldset>
        {!info.canRewind && info.blockedReason ? (
          <p className="rounded-sm border border-err/50 bg-err/10 p-2 text-xs text-err" role="alert">
            {info.blockedReason}
          </p>
        ) : null}
        <FeedbackLine feedback={rewind.feedback} />
        <div className="flex justify-end gap-2">
          <button type="button" className={`${BUTTON} min-h-11`} onClick={onClose}>
            Annuler
          </button>
          <button
            type="button"
            className={`${BUTTON_PRIMARY} min-h-11`}
            disabled={!info.canRewind || rewind.feedback.pending}
            onClick={() => rewind.run(mode)}
          >
            {rewind.feedback.pending ? 'Restauration…' : 'Rembobiner le worktree'}
          </button>
        </div>
      </div>
    </Modal>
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
  const resume = useApiAction((from: SessionInfo) =>
    apiPost<{ id: string; status: string }>(routes.sessionResume(id), {
      origin: { kind: 'studio-chat' },
      autoClose: false,
      title: sessionTitle(from),
      ...(isWorkflowSession(from) ? { prompt: TAKE_UP_PROMPT } : {}),
      // A PR fix denies whatever its own allowlist does not name; the chat asks the user instead.
      ...(from.origin?.kind === 'pr-fix' ? { permissionMode: 'ask' } : {}),
    }).then((next) => {
      if (next.status === 'queued') setQueued(true)
      else if (onSwitchSession) onSwitchSession(next.id)
      else return navigate({ to: '/sessions/$id', params: { id: next.id } })
    }),
  )
  const queryClient = useQueryClient()
  const cancel = useApiAction(() => apiPost(routes.sessionCancel(id)))
  const interrupt = useApiAction(() => apiPost(routes.sessionInterrupt(id)))
  const fork = useApiAction((turn: number) =>
    apiPost<ForkSessionResponse>(routes.sessionFork(id), { turn }).then((next) => {
      if (onSwitchSession) onSwitchSession(next.id)
      else return navigate({ to: '/sessions/$id', params: { id: next.id } })
    }),
  )
  const approvePlan = useApiAction(() =>
    apiPost<SetModeResponse>(routes.sessionMode(id), {
      mode: 'build',
      prompt: 'Plan validé. Implémente le plan proposé.',
    }).then((next) => {
      if (next.sessionId !== id) {
        if (onSwitchSession) onSwitchSession(next.sessionId)
        else return navigate({ to: '/sessions/$id', params: { id: next.sessionId } })
      }
    }),
  )
  const info = useSession(id)
  const git = useSessionGit(id).data
  const checkpoints = useSessionCheckpoints(id).data
  const [rewindTarget, setRewindTarget] = useState<SessionCheckpoint | null>(null)
  const [rewindNote, setRewindNote] = useState<string | null>(null)
  const session = info.data
  const activity = useSessionActivity(id, isLive(session?.status))
  const subagentControls = useSubagentControls(id, isLive(session?.status))
  const changes = useSessionChanges(id, isLive(session?.status))
  const isWidePanel = useIsWidePanel()
  const mobile = useIsMobile()
  const [desktopOpen, toggleDesktop] = useSidePanelOpen()
  const [drawerOpen, setDrawerOpen] = useState(false)
  const panelOpen = isWidePanel ? desktopOpen : drawerOpen
  const togglePanel = () => (isWidePanel ? toggleDesktop() : setDrawerOpen((value) => !value))
  const [panelTab, setPanelTab] = useState<PanelTab>('details')
  const prefs = useUiPrefs()
  const cwd = session?.workspace?.path ?? git?.worktreeRoot ?? undefined
  // « Exécuter » on a shell block: open the panel on its Terminal tab, then type the command there (Desk only).
  const runCommand = useCallback(
    (command: string) => {
      if (!cwd) return
      setPanelTab('terminal')
      if (isWidePanel) {
        if (!desktopOpen) toggleDesktop()
      } else setDrawerOpen(true)
      void runInSessionShell(id, cwd, command).catch(() => undefined)
    },
    [cwd, id, isWidePanel, desktopOpen, toggleDesktop],
  )
  const canRun = termAvailable() && cwd !== undefined
  // A file link of an answer opens in the side panel preview (relative paths start from the session folder).
  const [openFile, setOpenFile] = useState<{ path: string; n: number } | null>(null)
  const openLocalFile = useCallback(
    (path: string) => {
      setOpenFile((current) => ({ path: isLocalPath(path) || !cwd ? path : `${cwd.replace(/[/\\]$/, '')}/${path}`, n: (current?.n ?? 0) + 1 }))
      setPanelTab('details')
      if (isWidePanel) {
        if (!desktopOpen) toggleDesktop()
      } else setDrawerOpen(true)
    },
    [cwd, isWidePanel, desktopOpen, toggleDesktop],
  )
  const [now, setNow] = useState(0)
  const [browserTarget, setBrowserTarget] = useState<{ url: string; n: number } | null>(null)
  const absolutePath = useCallback((path: string) => (isLocalPath(path) || !cwd ? path : `${cwd.replace(/[/\\]$/, '')}/${path}`), [cwd])
  const showInBrowser = useCallback(
    (url: string) => {
      setBrowserTarget((current) => ({ url, n: (current?.n ?? 0) + 1 }))
      setPanelTab('browser')
      if (isWidePanel) {
        if (!desktopOpen) toggleDesktop()
      } else setDrawerOpen(true)
    },
    [isWidePanel, desktopOpen, toggleDesktop],
  )
  const sessionBrowser = useMemo<SessionBrowser>(
    () => ({
      open: (target) => {
        if (/^https?:\/\//i.test(target)) showInBrowser(target)
        else void localViewUrl(absolutePath(target)).then(showInBrowser, () => openLocalFile(target))
      },
      localViewUrl: (path) => localViewUrl(absolutePath(path)),
    }),
    [absolutePath, showInBrowser, openLocalFile],
  )
  // In the APK, web links of the page open in its browser tab (an overlay WebView): the WebView opens no new window.
  const inAppBrowser = isApk() && !compact
  useEffect(() => (inAppBrowser ? setInAppBrowser(sessionBrowser.open) : undefined), [inAppBrowser, sessionBrowser])
  const hasActivity = (activity.data?.total ?? 0) > 0
  useEffect(() => {
    if (!hasActivity) return
    const tick = () => setNow(Date.now())
    tick()
    const timer = window.setInterval(tick, 1000)
    return () => window.clearInterval(timer)
  }, [hasActivity])
  const stream = useSessionStream(id, session !== undefined)
  const subagents = useMemo(() => runningSubagentRows(subagentRows(stream.lines, activity.data)), [stream.lines, activity.data])
  const background = useMemo(() => backgroundRows(stream.lines, activity.data), [stream.lines, activity.data])
  const rename = useRenameSession()
  const [editingTitle, setEditingTitle] = useState(false)
  const [pending, setPending] = useState<Pending[]>([])
  const [pendingId, setPendingId] = useState(id)
  if (pendingId !== id) {
    setPendingId(id)
    setPending([])
    setEditingTitle(false)
  }
  const merged = withPending(stream.lines, pending)
  const streamUsers = stream.lines.filter((line) => line.kind === 'user').length
  const list = useRef<HTMLDivElement>(null)
  const following = useRef(true)
  useEffect(() => {
    const element = list.current
    if (element && following.current) element.scrollTop = element.scrollHeight
  }, [stream.lines, pending])
  if (info.isError) return <EmptyState icon="alert" title="Session introuvable." hint={info.error.message} />
  if (session === undefined) return <p className="text-ink-faint">Chargement…</p>
  const questions = session.pendingQuestion?.questions
  const permission = questions ? permissionOf(questions) : null
  const plan = stream.lines.findLast((line) => line.todos)?.todos ?? (session.tasks?.length ? session.tasks.map((t) => ({ content: t.subject, status: t.status })) : undefined)
  const agent = providerName(session.provider || 'Claude')
  const title = sessionTitle(session)
  const model = stream.model ?? session.model ?? null
  const busy = canReply(session.status) && session.status !== 'idle' && !questions && !stream.turnEnded
  const activeMode = session.effectivePermissionMode ?? session.permissionMode ?? 'default'
  const isPlanMode = activeMode === 'plan'
  const proposedPlan = extractProposedPlan(stream.lines, isPlanMode) ?? (isPlanMode && session.lastText?.trim() ? session.lastText : null)
  const grouped = groupByParent(session.prompt ? [{ id: -1, kind: 'user', text: session.prompt }, ...merged.lines] : merged.lines)
  const toolImages = imagesByTool(merged.lines)
  const hiddenReads = prefs.hideToolProgress ? grouped.roots.filter(isQuietRead).length : 0
  const blocks = blocksOf(grouped.roots.filter((line) => !(line.kind === 'image' && line.toolUseId && toolImages.has(line.toolUseId)) && !(prefs.hideToolProgress && isQuietRead(line))))
  // Only the answer still being written (the last line of a working session) defers its syntax colours.
  const tail = stream.lines.at(-1)
  const streamingId = busy && tail?.kind === 'text' ? tail.id : undefined
  return (
    <RunCommandContext.Provider value={canRun ? runCommand : null}>
    <OpenLocalFileContext.Provider value={openLocalFile}>
    <SessionBrowserContext.Provider value={sessionBrowser}>
    <SessionIdContext.Provider value={id}>
    <SessionCwdContext.Provider value={cwd ?? null}>
    <div className={`flex h-full min-h-0 flex-col ${compact ? 'rounded-card border border-line' : 'w-full flex-1'}`} {...(inAppBrowser ? { [IN_APP_BROWSER_SCOPE]: '' } : {})}>
      {mobile && !compact ? (
        <SessionMobileHeader
          session={session}
          git={git}
          activity={activity.data}
          now={now}
          busy={busy}
          panelOpen={panelOpen}
          onTogglePanel={togglePanel}
          onResume={() => resume.run(session)}
          resuming={resume.feedback.pending}
          onCancel={() => cancel.run()}
          cancelling={cancel.feedback.pending}
          onRename={(title) => rename.mutate({ id, title })}
          agent={<AgentInfo session={session} stream={stream} />}
        />
      ) : (
      <header className="flex shrink-0 flex-wrap items-center gap-x-2 border-b border-line px-3 py-1 min-[900px]:px-4 min-[900px]:py-1">
        {compact ? null : (
          <Link to="/sessions" className={`${SBTN_ICON} -ml-1`} aria-label="Retour aux sessions" title="Retour aux sessions">
            <Icon name="chevronLeft" size={16} />
          </Link>
        )}
        {editingTitle ? (
          <SessionTitleInput
            value={title}
            className="max-w-full min-w-0 flex-1 max-sm:min-w-[14ch] min-[900px]:max-w-[34ch] min-[900px]:flex-none"
            onCommit={(title) => {
              setEditingTitle(false)
              rename.mutate({ id, title })
            }}
            onCancel={() => setEditingTitle(false)}
          />
        ) : (
          <div className="flex max-w-full min-w-0 flex-1 items-center gap-1 max-sm:min-w-[14ch] min-[900px]:max-w-[38ch] min-[900px]:flex-none">
            <h1 className="min-w-0 truncate text-base leading-6 font-semibold text-ink min-[900px]:text-sm min-[900px]:leading-[22px]">{title}</h1>
            <RenameSessionButton title={title} onClick={() => setEditingTitle(true)} />
          </div>
        )}
        <div className="min-[900px]:flex-1" />
        <SessionStateLabel status={session.status} />
        {compact ? null : <SidePanelToggle open={panelOpen} onToggle={togglePanel} />}
        {!isLive(session.status) && isResumable(session) ? (
          <button type="button" className={SBTN_ICON} aria-label="Reprendre" title="Reprendre" disabled={resume.feedback.pending} onClick={() => resume.run(session)}>
            <Icon name="play" size={16} />
          </button>
        ) : null}
        {isCancellable(session.status) ? (
          <ActionButton
            icon="check"
            iconOnly
            dense
            label="Terminer"
            tone="quiet"
            confirm={endQuestion(session)}
            disabled={cancel.feedback.pending || session.status === 'cancelling'}
            onRun={() => cancel.run()}
          />
        ) : null}
        {onClose ? (
          <button type="button" className={SBTN_ICON} aria-label="Fermer le panneau de session" title="Fermer" onClick={onClose}>
            <Icon name="x" size={16} />
          </button>
        ) : null}
      </header>
      )}
      <div className="flex min-h-0 flex-1">
        <div className="flex min-w-0 flex-1 flex-col">
      <div className={`${COLUMN} shrink-0`}>
        <WorkflowBar session={session} />
        {(mobile && !compact) || (!compact && panelOpen) ? null : <AgentInfo session={session} stream={stream} />}
        {(compact || !panelOpen) && plan ? (
          <details open className="mb-2 rounded-sm border border-line bg-card px-3 py-2" aria-label="Plan">
            <summary className="min-h-6 cursor-pointer text-xs font-medium text-ink-muted pointer-coarse:py-3.5">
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
      </div>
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
        <div className={`${COLUMN} pt-4 pb-8 max-md:pt-2 max-md:pb-4`}>
          {grouped.roots.some((line) => line.kind === 'tool') ? (
            <div role="group" aria-label="Affichage des outils" className="mb-3 flex flex-wrap items-center gap-1 text-xs">
              <button type="button" aria-pressed={prefs.hideCodeDiffs} className={`rounded-sm border border-line px-1.5 py-0.5 pointer-coarse:min-h-11 ${prefs.hideCodeDiffs ? 'text-accent' : 'text-ink-muted hover:text-ink'}`} onClick={() => setHideCodeDiffs(!prefs.hideCodeDiffs)}>
                {prefs.hideCodeDiffs ? 'Diffs masqués' : 'Masquer les diffs'}
              </button>
              <button type="button" aria-pressed={prefs.hideToolProgress} className={`rounded-sm border border-line px-1.5 py-0.5 pointer-coarse:min-h-11 ${prefs.hideToolProgress ? 'text-accent' : 'text-ink-muted hover:text-ink'}`} onClick={() => setHideToolProgress(!prefs.hideToolProgress)}>
                {prefs.hideToolProgress ? `${hiddenReads} ${hiddenReads > 1 ? 'lectures masquées' : 'lecture masquée'}` : 'Masquer les lectures'}
              </button>
            </div>
          ) : null}
          <ol className="@container/chat flex flex-col [&>li]:mt-4 [&>li:first-child]:mt-0 [&>li[data-tool]+li[data-tool]]:mt-0.5">
            {(() => {
              let userTurn = 0
              return blocks.map((block, index) => {
                const first = firstLine(block)
                const previous = blocks[index - 1]
                const speaks = (first?.kind === 'text' || first?.kind === 'tool' || first?.kind === 'image') && (previous === undefined || (previous.type === 'line' && previous.line.kind === 'user'))
                const isUser = block.type === 'line' && block.line.kind === 'user'
                const turnNumber = isUser ? ++userTurn : 0
                const checkpoint = isUser ? checkpoints?.checkpoints.find((c) => c.turn === turnNumber) : undefined
                return (
                  <Fragment key={first?.id ?? index}>
                    {speaks ? <Speaker agent={agent} model={model} /> : null}
                    {block.type === 'tools' ? <ToolGroup lines={block.items} sessionId={id} toolImages={toolImages} /> : <Message line={block.line} sessionId={id} agent={agent} toolImages={toolImages} streaming={block.line.id === streamingId} kids={block.line.tool?.id ? grouped.children.get(block.line.tool.id) : undefined} />}
                    {isUser ? (
                      <li className="group mt-1! flex justify-end gap-1 opacity-0 transition-opacity hover:opacity-100 focus-within:opacity-100 pointer-coarse:opacity-100 [*:hover+&]:opacity-100">
                        <button
                          type="button"
                          className="inline-flex size-7 items-center justify-center rounded-sm text-ink-faint hover:bg-raised hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 pointer-coarse:size-11"
                          disabled={!checkpoints?.canFork || fork.feedback.pending}
                          title={checkpoints?.canFork ? 'Bifurquer' : (checkpoints?.forkBlockedReason ?? 'Bifurcation non disponible pour ce fournisseur')}
                          aria-label="Bifurquer"
                          onClick={() => fork.run(turnNumber)}
                        >
                          <Icon name="branch" size={14} />
                        </button>
                        <button
                          type="button"
                          className="inline-flex size-7 items-center justify-center rounded-sm text-ink-faint hover:bg-raised hover:text-ink pointer-coarse:size-11"
                          title="Copier"
                          aria-label="Copier"
                          onClick={() => copyOrTell(block.type === 'line' ? block.line.text : '')}
                        >
                          <Icon name="copy" size={14} />
                        </button>
                        {checkpoint ? (
                          <button
                            type="button"
                            className="inline-flex size-7 items-center justify-center rounded-sm text-ink-faint hover:bg-raised hover:text-ink pointer-coarse:size-11"
                            title={checkpoints?.canRewind ? 'Rembobiner' : (checkpoints?.blockedReason ?? 'Rembobiner')}
                            aria-label="Rembobiner"
                            onClick={() => setRewindTarget(checkpoint)}
                          >
                            <Icon name="undo" size={14} />
                          </button>
                        ) : null}
                      </li>
                    ) : null}
                  </Fragment>
                )
              })
            })()}
          </ol>
          {stream.status === 'unavailable' ? <p className="mt-2 text-xs text-ink-faint">Flux indisponible.</p> : null}
          {busy ? (
            <p className="mt-4 flex items-center gap-2 text-[13px] leading-5 text-ink-faint" role="status">
              <span aria-hidden="true" className="size-3 animate-spin rounded-full border-[1.5px] border-line-strong border-t-accent" />
              {agent} travaille…
              <span aria-hidden="true" className="inline-block h-3.5 w-[7px] animate-[s-blink_1.1s_steps(1)_infinite] bg-accent" />
            </p>
          ) : null}
        </div>
      </div>
      <div className={`${COLUMN} shrink-0 space-y-2 empty:hidden`}>
        {permission ? (
          <PermissionPrompt key={session.pendingQuestion?.toolUseId} sessionId={id} toolUseId={session.pendingQuestion?.toolUseId} question={permission.question} detail={permission.detail} />
        ) : questions ? (
          <QuestionForm key={session.pendingQuestion?.toolUseId} sessionId={id} toolUseId={session.pendingQuestion?.toolUseId} questions={questions} />
        ) : null}
        {queued ? <p className="text-xs text-ink-faint" role="status">Projet occupé : reprise mise en file d'attente.</p> : null}
        {isPlanMode && proposedPlan && !busy ? (
          <section className="@container space-y-2 rounded-card border border-accent/40 bg-card p-3" aria-label="Plan proposé">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <span className="text-sm font-medium text-ink">Plan proposé</span>
                <span className="rounded-xs border border-accent/40 bg-accent/10 px-1.5 py-0.5 text-[11px] font-medium text-accent">Mode Plan</span>
              </div>
              <button
                type="button"
                className={`${SBTN_PRIMARY} min-h-9 px-3 text-xs pointer-coarse:min-h-11 @max-md:w-full`}
                disabled={approvePlan.feedback.pending}
                onClick={() => approvePlan.run()}
              >
                {approvePlan.feedback.pending ? 'Validation…' : 'Valider le plan et construire'}
              </button>
            </div>
            <div className="max-h-56 overflow-auto rounded-sm border border-line bg-canvas p-2.5 text-sm">
              <Markdown source={proposedPlan} chat />
            </div>
            <FeedbackLine feedback={approvePlan.feedback} />
          </section>
        ) : null}
        {rewindNote ? (
          <p className="flex items-center justify-between gap-2 rounded-sm border border-line bg-raised px-3 py-1.5 text-xs text-ink-muted" role="status">
            <span>{rewindNote}</span>
            <button type="button" className="text-ink-faint hover:text-ink" onClick={() => setRewindNote(null)} aria-label="Fermer">×</button>
          </p>
        ) : null}
        <FeedbackLine feedback={resume.feedback} />
        <FeedbackLine feedback={cancel.feedback} />
        <FeedbackLine feedback={interrupt.feedback} />
        <FeedbackLine feedback={fork.feedback} />
      </div>
      {mobile ? (
        subagents.length > 0 || background.length > 0 ? (
          <div className="shrink-0 space-y-0.5 px-4 pt-1 min-[900px]:px-5">
            <SubagentsStatusPanel rows={subagents} sessionId={id} now={now} {...subagentControls} />
            <BackgroundPanel rows={background} />
          </div>
        ) : null
      ) : (
        <SessionTray git={git} cwd={cwd} files={changes.data?.files ?? []} subagents={subagents} background={background} sessionId={id} now={now} {...subagentControls} />
      )}
      <SessionComposer key={id} sessionId={id} status={session.status} locked={isRunByWorkflow(session)} fixedModel={isWorkflowSession(session)} agent={agent} model={model} effort={stream.effort ?? session.effort ?? null} busy={busy} onStop={() => interrupt.run()} onSwitchSession={onSwitchSession} onPending={(entry) => setPending((current) => [...current, { ...entry, base: current[0]?.base ?? streamUsers }])} onSettled={(settled) => setPending((current) => current.filter((entry) => entry.id !== settled))} />
        </div>
        {compact || !panelOpen ? null : (
          <SessionSidePanel
            git={git}
            now={now}
            files={changes.data?.files ?? []}
            todos={plan}
            sessionId={id}
            cwd={cwd}
            tab={panelTab}
            browserTarget={browserTarget}
            onTab={setPanelTab}
            drawer={!isWidePanel}
            onClose={() => setDrawerOpen(false)}
            session={session}
            stream={stream}
            subagents={subagents}
            background={background}
            busy={busy}
            live={isLive(session.status)}
            openFile={openFile}
            onSendToChat={(text) => window.dispatchEvent(new CustomEvent(CHAT_INSERT_EVENT, { detail: text }))}
          />
        )}
      </div>
      {rewindTarget && checkpoints ? (
        <RewindModal
          sessionId={id}
          checkpoint={rewindTarget}
          info={checkpoints}
          onClose={() => setRewindTarget(null)}
          onDone={(res) => {
            setRewindTarget(null)
            setRewindNote(res.note ?? `Worktree restauré au tour ${res.turn} (${res.sha.slice(0, 7)}).`)
            void queryClient.invalidateQueries({ queryKey: [...f1Keys.session(id), 'changes'] })
            void queryClient.invalidateQueries({ queryKey: [...f1Keys.session(id), 'git'] })
            void queryClient.invalidateQueries({ queryKey: [...f1Keys.session(id), 'checkpoints'] })
            if (res.newSessionId) {
              if (onSwitchSession) onSwitchSession(res.newSessionId)
              else void navigate({ to: '/sessions/$id', params: { id: res.newSessionId } })
            }
          }}
        />
      ) : null}
    </div>
    </SessionCwdContext.Provider>
    </SessionIdContext.Provider>
    </SessionBrowserContext.Provider>
    </OpenLocalFileContext.Provider>
    </RunCommandContext.Provider>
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
  return <SessionTerminal terminal={terminal} onClose={() => void navigate({ to: '/sessions' })} />
}
