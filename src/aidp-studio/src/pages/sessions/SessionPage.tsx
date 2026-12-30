import { Button } from '../../components/ui/Button'
import { useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate, useParams } from '@tanstack/react-router'
import { Fragment, memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { apiPost } from '../../api/http'
import { routes, useApiAction } from '../../api/actions'
import { f1Keys, useSession, useSessionActivity, useSessionChanges, useSessionCheckpoints, useSessionGit } from '../../api/f1queries'
import type { ForkSessionResponse } from '../../api/generated/ForkSessionResponse'
import type { SessionCheckpoint } from '../../api/generated/SessionCheckpoint'
import type { SetModeResponse } from '../../api/generated/SetModeResponse'
import type { SessionInfo, StreamLine, ToolCall } from '../../api/types'
import { ActionButton, FeedbackLine } from '../../components/ActionControls'
import { CopyButton } from '../../components/CopyButton'
import { IN_APP_BROWSER_SCOPE, isApk, openLocalFile as openWithSystem, setInAppBrowser } from '../../desk/native'
import { BUTTON, BUTTON_ICON } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { Skeleton } from '../../components/ui/Skeleton'
import { animate } from '../../lib/motion'
import { isLocalPath, Markdown, OpenLocalFileContext, RunCommandContext, SessionBrowserContext, SessionIdContext, type SessionBrowser } from '../issue/markdown'
import { CHAT_INSERT_EVENT, localViewUrl, VIEWABLE_FILE, withoutSuffix } from './localView'
import { SessionCwdContext } from './UnityChatCard'
import { termAvailable } from '../terminals/deskTerm'
import { runInSessionShell } from './sessionShell'
import { ChatImage } from './ChatImage'
import { QuestionForm } from '../issue/SessionPanel'
import { groupByParent, imagesByTool, useSessionStream } from '../issue/stream'
import { useDaemonTerminals } from '../../api/terminals'
import { SessionTerminal } from './SessionTerminal'
import { canReply, isCancellable, isLive } from './sessionState'
import { AgentId, AgentInfo, SubAgentLine, ToolGroup, ToolLine } from './SessionDetails'
import { isReadOnlyTool } from './toolView'
import { setHideCodeDiffs, setHideToolProgress, useUiPrefs } from '../../api/uiPrefs'
import { useIsMobile, useIsWidePanel } from '../../lib/media'
import { SessionMobileHeader } from './SessionMobileHeader'
import { SessionSidePanel, SidePanelToggle, useSidePanelOpen, type PanelTab } from './SessionSidePanel'
import { backgroundRows, BackgroundPanel, runningSubagentRows, subagentRows, SubagentsStatusPanel, useSubagentControls } from './SubagentsStatusPanel'
import { SessionStateLabel } from './SessionStatus'
import { RenameSessionButton, SessionTitleInput, useRenameSession } from './SessionTitleEditor'
import { SessionTray } from './SessionTray'
import { endQuestion, isResumable, isRunByWorkflow, isWorkflowSession, sessionTitle } from './sessionList'
import { WorkflowBar } from './WorkflowBar'
import { withPending, type Pending } from './composerFiles'
import { providerName } from '../../lib/providerLabel'
import { QuestionLine } from './QuestionLine'
import { ChatErrorLine, UserBubble } from './ChatCard'
import { PermissionPrompt } from './PermissionPrompt'
import { permissionOf } from './permission'
import { RewindModal } from './RewindModal'
import { SessionComposer } from './SessionComposer'
import { WorkIndicator } from './WorkIndicator'

/** First message of a chat that takes up an ended workflow session: without it the agent would go on with its step. */
const TAKE_UP_PROMPT = "L'utilisateur reprend cette session à la main. Ne relance aucun travail : résume en quelques lignes où tu en es et ce qui bloque, puis attends sa consigne."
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

const Message = memo(function Message({ line, sessionId, agent, kids, streaming = false, toolImages, subagentModels, subagentActivities, selectedSubagentId, onOpenSubagent }: { line: StreamLine; sessionId: string; agent: string; kids?: StreamLine[] | undefined; streaming?: boolean; toolImages?: ReadonlyMap<string, string[]> | undefined; subagentModels?: ReadonlyMap<string, string> | undefined; subagentActivities?: ReadonlyMap<string, string> | undefined; selectedSubagentId?: string | null | undefined; onOpenSubagent?: ((id: string) => void) | undefined }) {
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
        const subagentId = line.tool.id ?? String(line.id)
        return (
          <SubAgentLine
            line={line}
            tool={line.tool}
            agent={agent}
            sessionId={sessionId}
            model={subagentModels?.get(subagentId)}
            activity={subagentActivities?.get(subagentId)}
            selected={selectedSubagentId === subagentId}
            onOpen={onOpenSubagent ? () => onOpenSubagent(subagentId) : undefined}
          >
            {kids?.length ? kids.map((kid) => <Message key={kid.id} line={kid} sessionId={sessionId} agent={agent} subagentModels={subagentModels} subagentActivities={subagentActivities} selectedSubagentId={selectedSubagentId} onOpenSubagent={onOpenSubagent} />) : null}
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

/** How far from the bottom the list still follows new messages. */
const FOLLOW_SLACK_PX = 80

/** After this long on screen, what arrives is live: the history is in. */
const HISTORY_MS = 1500

/** The list of blocks. A block of the agent that arrives live settles in; the text being written stays still. */
function Feed({ tail, children }: { tail: Block | undefined; children: ReactNode }) {
  const list = useRef<HTMLOListElement>(null)
  const since = useRef(0)
  const line = tail && firstLine(tail)
  const id = line?.id
  const own = line?.kind === 'user'
  useEffect(() => {
    since.current = performance.now()
  }, [])
  useLayoutEffect(() => {
    const row = list.current?.lastElementChild
    if (row && !own && since.current > 0 && performance.now() - since.current > HISTORY_MS) animate(row, [{ opacity: 0, transform: 'translateY(6px)' }, { opacity: 1, transform: 'none' }], 180)
  }, [id, own])
  return (
    <ol ref={list} className="@container/chat flex flex-col [&>li]:mt-4 [&>li:first-child]:mt-0 [&>li[data-tool]+li[data-tool]]:mt-0.5">
      {children}
    </ol>
  )
}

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
      else if (next.id === id) return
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
    }),
  )
  const info = useSession(id)
  const session = info.data
  const isWidePanel = useIsWidePanel()
  const mobile = useIsMobile()
  const [desktopOpen, toggleDesktop] = useSidePanelOpen()
  const [drawerOpen, setDrawerOpen] = useState(false)
  const panelOpen = isWidePanel ? desktopOpen : drawerOpen
  const loadDetails = !mobile || panelOpen
  const git = useSessionGit(id, loadDetails).data
  const checkpoints = useSessionCheckpoints(id).data
  const [rewindTarget, setRewindTarget] = useState<SessionCheckpoint | null>(null)
  const [rewindNote, setRewindNote] = useState<string | null>(null)
  const activity = useSessionActivity(id, isLive(session?.status))
  const subagentControls = useSubagentControls(id, isLive(session?.status))
  const changes = useSessionChanges(id, isLive(session?.status), loadDetails)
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
        if (/^https?:\/\//i.test(target)) return showInBrowser(target)
        const file = withoutSuffix(target)
        if (!VIEWABLE_FILE.test(target)) return openLocalFile(file)
        // A page the daemon does not serve (outside the session's folders) goes to the system browser in the Desk; the panel says why elsewhere.
        const refused = () => openWithSystem(absolutePath(file)).then((done) => done || openLocalFile(file), () => openLocalFile(file))
        void localViewUrl(absolutePath(target)).then(showInBrowser, refused)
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
  const stream = useSessionStream(id, session !== undefined, isLive(session?.status))
  const [selectedSubagent, setSelectedSubagent] = useState<{ id: string; n: number } | null>(null)
  const openSubagent = useCallback(
    (subagentId: string) => {
      setSelectedSubagent((current) => ({ id: subagentId, n: (current?.n ?? 0) + 1 }))
      setPanelTab('details')
      if (isWidePanel) {
        if (!desktopOpen) toggleDesktop()
      } else setDrawerOpen(true)
    },
    [isWidePanel, desktopOpen, toggleDesktop],
  )
  const allSubagents = useMemo(() => subagentRows(stream.lines, activity.data), [stream.lines, activity.data])
  const subagents = useMemo(() => runningSubagentRows(allSubagents), [allSubagents])
  const subagentModels = useMemo(() => new Map(allSubagents.flatMap((row) => (row.model ? [[row.id, row.model] as const] : []))), [allSubagents])
  const subagentActivities = useMemo(() => new Map(allSubagents.flatMap((row) => (row.activity ? [[row.id, row.activity] as const] : []))), [allSubagents])
  const selectedSubagentRow = useMemo(() => {
    if (!selectedSubagent) return null
    const baseId = selectedSubagent.id.split('#')[0]
    return allSubagents.find((row) => row.id === selectedSubagent.id) ?? allSubagents.find((row) => row.id === baseId) ?? null
  }, [allSubagents, selectedSubagent])
  const background = useMemo(() => backgroundRows(stream.lines, activity.data), [stream.lines, activity.data])
  const rename = useRenameSession()
  const [editingTitle, setEditingTitle] = useState(false)
  const [pending, setPending] = useState<Pending[]>([])
  const [pendingId, setPendingId] = useState(id)
  if (pendingId !== id) {
    setPendingId(id)
    setPending([])
    setEditingTitle(false)
    setSelectedSubagent(null)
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
  if (session === undefined) return <Skeleton />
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
          <Link to="/sessions" className={`${BUTTON_ICON} -ml-1`} aria-label="Retour aux sessions" title="Retour aux sessions">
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
          <Button variant="icon" aria-label="Reprendre" title="Reprendre" disabled={resume.feedback.pending} onClick={() => resume.run(session)}>
            <Icon name="play" size={16} />
          </Button>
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
          <Button variant="icon" aria-label="Fermer le panneau de session" title="Fermer" onClick={onClose}>
            <Icon name="x" size={16} />
          </Button>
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
        // `relative` keeps the sr-only (absolute) tool names inside this scroller: without it they stretch the whole page.
        className="relative min-h-0 flex-1 overflow-auto"
        onScroll={(event) => {
          const element = event.currentTarget
          following.current = element.scrollHeight - element.scrollTop - element.clientHeight <= FOLLOW_SLACK_PX
        }}
      >
        <div className={`${COLUMN} pt-4 pb-8 max-md:pt-2 max-md:pb-4`}>
          {grouped.roots.some((line) => line.kind === 'tool') ? (
            <div role="group" aria-label="Affichage des outils" className="mb-3 flex flex-wrap items-center gap-1 text-xs">
              <Button aria-pressed={prefs.hideCodeDiffs} className={prefs.hideCodeDiffs ? 'text-accent' : 'text-ink-muted hover:text-ink'} onClick={() => setHideCodeDiffs(!prefs.hideCodeDiffs)}>
                {prefs.hideCodeDiffs ? 'Diffs masqués' : 'Masquer les diffs'}
              </Button>
              <Button aria-pressed={prefs.hideToolProgress} className={prefs.hideToolProgress ? 'text-accent' : 'text-ink-muted hover:text-ink'} onClick={() => setHideToolProgress(!prefs.hideToolProgress)}>
                {prefs.hideToolProgress ? `${hiddenReads} ${hiddenReads > 1 ? 'lectures masquées' : 'lecture masquée'}` : 'Masquer les lectures'}
              </Button>
            </div>
          ) : null}
          <Feed key={id} tail={blocks.at(-1)}>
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
                    {block.type === 'tools' ? <ToolGroup lines={block.items} sessionId={id} toolImages={toolImages} /> : <Message line={block.line} sessionId={id} agent={agent} toolImages={toolImages} streaming={block.line.id === streamingId} kids={block.line.tool?.id ? grouped.children.get(block.line.tool.id) : undefined} subagentModels={subagentModels} subagentActivities={subagentActivities} selectedSubagentId={selectedSubagent?.id ?? null} onOpenSubagent={compact ? undefined : openSubagent} />}
                    {isUser ? (
                      <li className="group mt-1! flex justify-end gap-1 opacity-0 transition-opacity hover:opacity-100 focus-within:opacity-100 pointer-coarse:opacity-100 [*:hover+&]:opacity-100">
                        <Button
                          variant="icon"
                          className="disabled:cursor-not-allowed disabled:opacity-40"
                          disabled={!checkpoints?.canFork || fork.feedback.pending}
                          title={checkpoints?.canFork ? 'Bifurquer' : (checkpoints?.forkBlockedReason ?? 'Bifurcation non disponible pour ce fournisseur')}
                          aria-label="Bifurquer"
                          onClick={() => fork.run(turnNumber)}
                        >
                          <Icon name="branch" size={14} />
                        </Button>
                        <CopyButton text={block.type === 'line' ? block.line.text : ''} />
                        {checkpoint ? (
                          <Button
                            variant="icon"
                            title={checkpoints?.canRewind ? 'Rembobiner' : (checkpoints?.blockedReason ?? 'Rembobiner')}
                            aria-label="Rembobiner"
                            onClick={() => setRewindTarget(checkpoint)}
                          >
                            <Icon name="undo" size={14} />
                          </Button>
                        ) : null}
                      </li>
                    ) : null}
                  </Fragment>
                )
              })
            })()}
          </Feed>
          {stream.status === 'unavailable' ? <p className="mt-2 text-xs text-ink-faint">Flux indisponible.</p> : null}
          {busy ? (
            <WorkIndicator agent={agent} />
          ) : null}
        </div>
      </div>
      <div className={`${COLUMN} shrink-0 space-y-2 pt-1 empty:hidden`}>
        {permission ? (
          <PermissionPrompt key={session.pendingQuestion?.toolUseId} sessionId={id} toolUseId={session.pendingQuestion?.toolUseId} question={permission.question} detail={permission.detail} />
        ) : questions ? (
          <QuestionForm key={session.pendingQuestion?.toolUseId} sessionId={id} toolUseId={session.pendingQuestion?.toolUseId} questions={questions} collapsible sheet={mobile && !compact} />
        ) : null}
        {queued && !isLive(session.status) ? <p className="text-xs text-ink-faint" role="status">Projet occupé : reprise mise en file d'attente.</p> : null}
        {isPlanMode && proposedPlan && !busy ? (
          <section className="@container space-y-2 rounded-card border border-accent/40 bg-card p-3" aria-label="Plan proposé">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <span className="text-sm font-medium text-ink">Plan proposé</span>
                <span className="rounded-xs border border-accent/40 bg-accent/10 px-1.5 py-0.5 text-[11px] font-medium text-accent">Mode Plan</span>
              </div>
              <Button
                variant="primary"
                size="sm"
                className="min-h-9 pointer-coarse:min-h-11 @max-md:w-full"
                disabled={approvePlan.feedback.pending}
                onClick={() => approvePlan.run()}
              >
                {approvePlan.feedback.pending ? 'Validation…' : 'Valider le plan et construire'}
              </Button>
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
            <Button variant="bare" className="text-ink-faint hover:text-ink" onClick={() => setRewindNote(null)} aria-label="Fermer">×</Button>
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
            <SubagentsStatusPanel rows={subagents} sessionId={id} now={now} onOpen={compact ? undefined : openSubagent} {...subagentControls} />
            <BackgroundPanel rows={background} />
          </div>
        ) : null
      ) : (
        <SessionTray git={git} cwd={cwd} files={changes.data?.files ?? []} subagents={subagents} background={background} sessionId={id} now={now} onOpenSubagent={compact ? undefined : openSubagent} {...subagentControls} />
      )}
      <SessionComposer key={id} sessionId={id} status={session.status} locked={isRunByWorkflow(session)} fixedModel={isWorkflowSession(session)} agent={agent} model={model} effort={stream.effort ?? session.effort ?? null} busy={busy} onStop={() => interrupt.run()} onPending={(entry) => setPending((current) => [...current, { ...entry, base: current[0]?.base ?? streamUsers }])} onSettled={(settled) => setPending((current) => current.filter((entry) => entry.id !== settled))} />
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
            selectedSubagent={selectedSubagentRow}
            selectedSubagentSeq={selectedSubagent?.n ?? 0}
            selectedSubagentChildren={
              selectedSubagentRow && grouped.children.get(selectedSubagentRow.id)?.length
                ? grouped.children.get(selectedSubagentRow.id)!.map((kid) => (
                    <Message key={kid.id} line={kid} sessionId={id} agent={agent} subagentModels={subagentModels} subagentActivities={subagentActivities} selectedSubagentId={selectedSubagent?.id ?? null} onOpenSubagent={openSubagent} />
                  ))
                : undefined
            }
            onOpenSubagent={openSubagent}
            onClearSubagent={() => setSelectedSubagent(null)}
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
    if (terminals.isPending) return <Skeleton />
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
