import { Link, useNavigate } from '@tanstack/react-router'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { apiPost, gateDecision, routes, stepChoices, useApiAction } from '../../api/actions'
import { useFlow, useInbox, useSession, useTickets } from '../../api/f1queries'
import type { FlowDecision, InboxEntry, Ticket } from '../../api/types'
import { ActionButton, FeedbackLine } from '../../components/ActionControls'
import { GateContext } from '../../components/GateContext'
import { BUTTON, BUTTON_DANGER, SBTN_GHOST, SBTN_PRIMARY, SBTN_SECONDARY } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon, type IconName } from '../../components/ui/Icon'
import { PageHeader } from '../../components/ui/PageHeader'
import { Pill } from '../../components/ui/Pill'
import { isEditable } from '../../lib/shortcuts'
import { ticketNumber } from '../board/columns'
import { QuestionForm } from '../issue/SessionPanel'
import { ALLOW, DENY, REPLY_SENT_LABEL, useSessionReply } from '../sessions/permission'
import { permissionOf } from '../sessions/SessionPage'
import { openSessionInWorkspace } from '../sessions/sessionMeta'
import { groupInbox, inboxTotal } from './groups'
import { ModelUpdateBody } from './ModelUpdateCard'
import { countByCategory, filterInboxItems, flattenInbox, resolveInboxShortcut, type InboxFilter, type UnifiedInboxItem } from './queue'

const ITEM_ICON: Record<UnifiedInboxItem['kind'], IconName> = {
  question: 'shield',
  merge: 'pr',
  budget: 'budget',
  decision: 'bolt',
  blocked: 'alert',
  modelUpdate: 'sparkles',
  other: 'inbox',
}

const ITEM_BADGE: Record<UnifiedInboxItem['kind'], string> = {
  question: 'Permission',
  merge: 'PR à valider',
  budget: 'Budget',
  decision: 'Décision',
  blocked: 'Ticket bloqué',
  modelUpdate: 'Nouveau modèle',
  other: 'À consulter',
}

const FILTER_TABS: readonly { id: InboxFilter; label: string }[] = [
  { id: 'all', label: 'Tout' },
  { id: 'permissions', label: 'Permissions' },
  { id: 'pr', label: 'PR' },
  { id: 'blocked', label: 'Bloqués' },
]

interface DetailActions {
  approve?: (() => void) | undefined
  reject?: (() => void) | undefined
  open?: (() => void) | undefined
}

function DecisionDetail({
  decision,
  approveLabel,
  rejectLabel,
  showDiff,
  onActions,
}: {
  decision: FlowDecision
  approveLabel: string
  rejectLabel?: string
  showDiff?: boolean
  onActions: (actions: DetailActions) => void
}) {
  const navigate = useNavigate()
  const inbox = useFlow(decision.key).data?.inbox
  const choices = stepChoices(inbox, decision.stepId)
  const gate = [...(inbox ?? [])].reverse().find((item) => item.step === decision.stepId && !item.resolved_at)
  const [confirmingReject, setConfirmingReject] = useState(false)
  const post = useApiAction((verb: 'approve' | 'reject') => {
    const request = gateDecision(decision.key, decision.stepId, verb === 'approve', choices)
    return apiPost(request.path, request.body)
  })
  const openTicket = useCallback(() => void navigate({ to: '/issue/$key', params: { key: decision.key } }), [navigate, decision.key])
  const runRef = useRef(post.run)
  useEffect(() => {
    runRef.current = post.run
    onActions({
      approve: () => runRef.current('approve'),
      reject: rejectLabel ? () => setConfirmingReject(true) : undefined,
      open: openTicket,
    })
  }, [onActions, rejectLabel, openTicket, post.run])
  return (
    <>
      <div className="min-h-0 flex-1 space-y-3.5 overflow-y-auto px-5 py-3.5">
        <dl className="grid grid-cols-[90px_1fr] gap-x-3 gap-y-1 text-xs">
          <dt className="text-ink-faint">Ticket</dt>
          <dd className="font-mono text-ink">{decision.key}</dd>
          <dt className="text-ink-faint">Étape</dt>
          <dd className="font-mono text-ink">{decision.stepId}</dd>
        </dl>
        {gate ? <GateContext prompt={gate.prompt} context={gate.context} /> : null}
        <FeedbackLine feedback={post.feedback} />
      </div>
      <div className="flex flex-wrap items-center gap-2 border-t border-line bg-panel px-5 py-3">
        <button type="button" className={SBTN_PRIMARY} disabled={post.feedback.pending} onClick={() => post.run('approve')}>
          <Icon name="check" size={14} />
          {approveLabel}
          <kbd className="ml-1 hidden sm:inline">a</kbd>
        </button>
        {rejectLabel ? (
          confirmingReject ? (
            <span className="inline-flex flex-wrap items-center gap-1.5 rounded-sm border border-line-strong bg-raised px-2 py-1 text-xs text-ink" role="alert">
              {`${rejectLabel} ${decision.key} ?`}
              <button
                type="button"
                className={BUTTON_DANGER}
                onClick={() => {
                  setConfirmingReject(false)
                  post.run('reject')
                }}
              >
                Oui, confirmer
              </button>
              <button type="button" className={BUTTON} onClick={() => setConfirmingReject(false)}>
                Non
              </button>
            </span>
          ) : (
            <ActionButton label={rejectLabel} tone="danger" confirm={`${rejectLabel} ${decision.key} ?`} onRun={() => post.run('reject')} />
          )
        ) : null}
        {showDiff ? (
          <Link to="/diff" search={{ key: decision.key }} className={`${SBTN_GHOST} ml-auto`}>
            <Icon name="pr" size={14} />
            Voir le diff
          </Link>
        ) : null}
        <Link to="/issue/$key" params={{ key: decision.key }} className={`${SBTN_GHOST} ${showDiff ? '' : 'ml-auto'}`}>
          <Icon name="external" size={14} />
          Ouvrir le ticket
        </Link>
      </div>
    </>
  )
}

function QuestionDetail({ entry, onActions }: { entry: InboxEntry; onActions: (actions: DetailActions) => void }) {
  const navigate = useNavigate()
  const session = useSession(entry.sessionId ?? null).data
  const toolUseId = session?.pendingQuestion?.toolUseId
  const questions = session?.pendingQuestion?.questions
  const permission = questions ? permissionOf(questions) : null
  const reply = useSessionReply(entry.sessionId ?? '', toolUseId)
  const sendAnswer = useCallback(
    (answer: string) => {
      if (!entry.sessionId || !permission || reply.locked) return
      reply.run({ answers: { [permission.question]: { answer } } })
    },
    [entry.sessionId, permission, reply],
  )
  const openSession = useCallback(() => {
    if (!entry.sessionId) return
    openSessionInWorkspace(entry.sessionId)
    void navigate({ to: '/sessions' })
  }, [entry.sessionId, navigate])
  const sendRef = useRef(sendAnswer)
  useEffect(() => {
    sendRef.current = sendAnswer
    onActions({
      approve: permission && !reply.locked ? () => sendRef.current(ALLOW) : undefined,
      reject: permission && !reply.locked ? () => sendRef.current(DENY) : undefined,
      open: entry.sessionId ? openSession : undefined,
    })
  }, [onActions, permission, reply.locked, entry.sessionId, openSession, sendAnswer])
  return (
    <>
      <div className="min-h-0 flex-1 space-y-3.5 overflow-y-auto px-5 py-3.5">
        {entry.detail ? <p className="text-xs text-ink-muted">{entry.detail}</p> : null}
        {permission ? (
          <pre className="max-h-48 overflow-auto rounded-md border border-line-strong bg-canvas px-3.5 py-2.5 font-mono text-[12.5px] leading-relaxed whitespace-pre-wrap text-ink">
            {permission.detail}
          </pre>
        ) : entry.sessionId && questions ? (
          <QuestionForm key={toolUseId} sessionId={entry.sessionId} toolUseId={toolUseId} questions={questions} />
        ) : (
          <p className="text-xs text-ink-faint">Chargement de la session…</p>
        )}
        <FeedbackLine feedback={reply.feedback} doneLabel={REPLY_SENT_LABEL} keepDone />
      </div>
      <div className="flex flex-wrap items-center gap-2 border-t border-line bg-panel px-5 py-3">
        {permission ? (
          <>
            <button type="button" className={SBTN_PRIMARY} disabled={reply.locked} onClick={() => sendAnswer(ALLOW)}>
              <Icon name="check" size={14} />
              Autoriser
              <kbd className="ml-1 hidden sm:inline">a</kbd>
            </button>
            <button type="button" className={SBTN_SECONDARY} disabled={reply.locked} onClick={() => sendAnswer(DENY)}>
              <Icon name="x" size={14} />
              Refuser
              <kbd className="ml-1 hidden sm:inline">r</kbd>
            </button>
          </>
        ) : null}
        {entry.sessionId ? (
          <button type="button" className={`${SBTN_GHOST} ml-auto`} onClick={openSession}>
            <Icon name="chat" size={14} />
            Ouvrir la session
          </button>
        ) : null}
      </div>
    </>
  )
}

function BlockedDetail({ ticket, reason, onActions }: { ticket: Ticket; reason: string | null; onActions: (actions: DetailActions) => void }) {
  const navigate = useNavigate()
  const post = useApiAction(() =>
    apiPost(routes.ticketStatus(ticket.key), { status: 'todo', reason: 'débloquée depuis l’Inbox' }),
  )
  const openTicket = useCallback(() => void navigate({ to: '/issue/$key', params: { key: ticket.key } }), [navigate, ticket.key])
  const runRef = useRef(post.run)
  useEffect(() => {
    runRef.current = post.run
    onActions({ approve: () => runRef.current(), open: openTicket })
  }, [onActions, openTicket, post.run])
  return (
    <>
      <div className="min-h-0 flex-1 space-y-3.5 overflow-y-auto px-5 py-3.5">
        <dl className="grid grid-cols-[90px_1fr] gap-x-3 gap-y-1 text-xs">
          <dt className="text-ink-faint">Ticket</dt>
          <dd className="font-mono text-ink">{ticketNumber(ticket)}</dd>
          <dt className="text-ink-faint">Statut</dt>
          <dd>{reason ? <Pill tone="warn">{reason}</Pill> : <span className="text-ink-muted">{ticket.status === 'blocked' ? 'bloqué' : ticket.status}</span>}</dd>
        </dl>
        <FeedbackLine feedback={post.feedback} />
      </div>
      <div className="flex flex-wrap items-center gap-2 border-t border-line bg-panel px-5 py-3">
        <button type="button" className={SBTN_PRIMARY} disabled={post.feedback.pending} onClick={() => post.run()}>
          <Icon name="check" size={14} />
          Remettre prête
          <kbd className="ml-1 hidden sm:inline">a</kbd>
        </button>
        <Link to="/issue/$key" params={{ key: ticket.key }} className={`${SBTN_GHOST} ml-auto`}>
          <Icon name="external" size={14} />
          Ouvrir le ticket
        </Link>
      </div>
    </>
  )
}

function ModelUpdateDetail({ onActions }: { onActions: (actions: DetailActions) => void }) {
  useEffect(() => {
    onActions({})
  }, [onActions])
  return (
    <div className="min-h-0 flex-1 overflow-y-auto px-4 py-3.5 sm:px-5">
      <ModelUpdateBody />
    </div>
  )
}

function OtherDetail({ entry, onActions }: { entry: InboxEntry; onActions: (actions: DetailActions) => void }) {
  useEffect(() => {
    onActions({})
  }, [onActions])
  return (
    <div className="min-h-0 flex-1 space-y-2 overflow-y-auto px-5 py-3.5">
      {entry.detail ? <p className="text-sm text-ink-soft">{entry.detail}</p> : <p className="text-xs text-ink-faint">Aucun détail supplémentaire.</p>}
    </div>
  )
}

export default function InboxPage() {
  const inbox = useInbox()
  const tickets = useTickets()
  const [filter, setFilter] = useState<InboxFilter>('all')
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const actionsRef = useRef<DetailActions>({})
  const setActions = useCallback((next: DetailActions) => {
    actionsRef.current = next
  }, [])

  const groups = useMemo(() => groupInbox(inbox.data ?? [], tickets.data ?? []), [inbox.data, tickets.data])
  const allItems = useMemo(() => flattenInbox(groups), [groups])
  const counts = useMemo(() => countByCategory(allItems), [allItems])
  const visible = useMemo(() => filterInboxItems(allItems, filter), [allItems, filter])

  const selectedIndex = useMemo(() => {
    if (visible.length === 0) return -1
    const idx = selectedId ? visible.findIndex((i) => i.id === selectedId) : 0
    return idx >= 0 ? idx : 0
  }, [visible, selectedId])
  const selected = selectedIndex >= 0 ? visible[selectedIndex] : undefined

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || isEditable(event.target)) return
      const action = resolveInboxShortcut(event)
      if (!action) return
      if (action === 'next' && visible.length > 0) {
        event.preventDefault()
        const next = visible[Math.min(visible.length - 1, Math.max(0, selectedIndex + 1))]
        if (next) setSelectedId(next.id)
      } else if (action === 'prev' && visible.length > 0) {
        event.preventDefault()
        const prev = visible[Math.max(0, selectedIndex - 1)]
        if (prev) setSelectedId(prev.id)
      } else if (action === 'approve' && actionsRef.current.approve) {
        event.preventDefault()
        actionsRef.current.approve()
      } else if (action === 'reject' && actionsRef.current.reject) {
        event.preventDefault()
        actionsRef.current.reject()
      } else if (action === 'open' && actionsRef.current.open) {
        event.preventDefault()
        actionsRef.current.open()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [visible, selectedIndex])

  if (inbox.isPending) return <p className="p-4 text-ink-faint">Chargement…</p>
  if (inbox.isError) return <p className="p-4 text-err">Inbox illisible : {inbox.error.message}</p>
  const total = inboxTotal(groups)

  return (
    <div className="flex min-h-full w-full flex-col">
      <PageHeader
        title="Inbox"
        subtitle={
          total === 0
            ? 'Tout ce qui attend une décision apparaît ici.'
            : `${total} élément${total > 1 ? 's' : ''} en attente · ${counts.permissions} permission${counts.permissions > 1 ? 's' : ''}`
        }
      />
      {total === 0 ? (
        <div className="p-4">
          <EmptyState title="Rien n'attend de décision." hint="Les merges, questions de session et issues bloquées arriveront ici." />
        </div>
      ) : (
        <>
          <div className="grid min-h-0 flex-1 overflow-hidden md:grid-cols-[400px_minmax(0,1fr)] lg:grid-cols-[460px_minmax(0,1fr)]">
            <div className="flex min-h-0 flex-col border-b border-line bg-panel md:border-r md:border-b-0">
              <div className="flex flex-wrap gap-1 border-b border-line px-2.5 py-2" role="tablist" aria-label="Filtres de l'Inbox">
                {FILTER_TABS.map((tab) => {
                  const pressed = filter === tab.id
                  return (
                    <button
                      key={tab.id}
                      type="button"
                      role="tab"
                      aria-selected={pressed}
                      onClick={() => setFilter(tab.id)}
                      className={`inline-flex h-7 items-center gap-1.5 rounded-sm border px-2.5 text-xs font-medium transition-colors ${
                        pressed ? 'border-line-strong bg-raised text-ink' : 'border-transparent text-ink-muted hover:bg-card hover:text-ink'
                      }`}
                    >
                      <span>{tab.label}</span>
                      <span className="font-mono text-[11px] text-ink-faint tabular-nums">{counts[tab.id]}</span>
                    </button>
                  )
                })}
              </div>
              <ul className="min-h-0 flex-1 overflow-y-auto" aria-label="File d'approbations">
                {visible.length === 0 ? (
                  <li className="px-3 py-6 text-center text-xs text-ink-faint">Aucun élément dans ce filtre.</li>
                ) : (
                  visible.map((item) => {
                    const current = selected?.id === item.id
                    return (
                      <li key={item.id}>
                        <button
                          type="button"
                          aria-current={current ? 'true' : undefined}
                          onClick={() => setSelectedId(item.id)}
                          className={`grid h-[42px] w-full grid-cols-[12px_16px_minmax(0,1fr)] items-center gap-2 border-b border-line px-3 text-left transition-colors ${
                            current ? 'bg-raised shadow-[inset_0_0_0_1px_var(--color-accent)]' : 'hover:bg-card'
                          }`}
                        >
                          <span className="flex items-center justify-center">
                            {current ? <span aria-hidden="true" className="size-1.5 rounded-full bg-accent" /> : null}
                          </span>
                          <Icon name={ITEM_ICON[item.kind]} size={15} className={current ? 'text-accent' : 'text-ink-faint'} />
                          <span className="min-w-0 leading-tight">
                            <span className="block truncate text-[13px] text-ink">{item.label}</span>
                            <span className="block truncate font-mono text-[11px] text-ink-faint">{item.meta}</span>
                          </span>
                        </button>
                      </li>
                    )
                  })
                )}
              </ul>
            </div>
            <section className="flex min-h-0 min-w-0 flex-col bg-canvas" aria-label="Détail de l'élément">
              {selected ? (
                <>
                  <div className="flex flex-col gap-1.5 border-b border-line px-5 pt-3.5 pb-3">
                    <div className="flex items-center gap-2.5">
                      <span className="inline-flex h-5 shrink-0 items-center gap-1 whitespace-nowrap rounded-xs border border-line px-1.5 text-[11px] font-medium text-ink-muted">
                        <Icon name={ITEM_ICON[selected.kind]} size={12} />
                        {ITEM_BADGE[selected.kind]}
                      </span>
                      <span className="truncate font-mono text-xs text-ink-faint">{selected.meta}</span>
                      <span className="ml-auto shrink-0 font-mono text-xs text-ink-faint tabular-nums">
                        {selectedIndex + 1} sur {visible.length}
                      </span>
                    </div>
                    <h2 className="text-[22px] leading-tight font-semibold text-ink">{selected.label}</h2>
                  </div>
                  {selected.kind === 'merge' ? (
                    <DecisionDetail key={selected.id} decision={selected.decision} approveLabel="Merger" showDiff onActions={setActions} />
                  ) : selected.kind === 'budget' ? (
                    <DecisionDetail key={selected.id} decision={selected.decision} approveLabel="Autoriser" rejectLabel="Refuser" onActions={setActions} />
                  ) : selected.kind === 'decision' ? (
                    <DecisionDetail key={selected.id} decision={selected.decision} approveLabel="Approuver" rejectLabel="Rejeter" onActions={setActions} />
                  ) : selected.kind === 'question' ? (
                    <QuestionDetail key={selected.id} entry={selected.entry} onActions={setActions} />
                  ) : selected.kind === 'blocked' ? (
                    <BlockedDetail key={selected.id} ticket={selected.ticket} reason={selected.reason} onActions={setActions} />
                  ) : selected.kind === 'modelUpdate' ? (
                    <ModelUpdateDetail key={selected.id} onActions={setActions} />
                  ) : selected.kind === 'other' ? (
                    <OtherDetail key={selected.id} entry={selected.entry} onActions={setActions} />
                  ) : null}
                </>
              ) : null}
            </section>
          </div>
          <div className="hidden h-8 flex-none items-center gap-4 border-t border-line bg-panel px-4 text-xs text-ink-muted md:flex">
            <span className="flex items-center gap-1.5">
              <kbd>j</kbd> <kbd>k</kbd> naviguer
            </span>
            <span className="flex items-center gap-1.5">
              <kbd>a</kbd> approuver
            </span>
            <span className="flex items-center gap-1.5">
              <kbd>r</kbd> refuser
            </span>
            <span className="flex items-center gap-1.5">
              <kbd>Entrée</kbd> ouvrir
            </span>
          </div>
        </>
      )}
    </div>
  )
}
