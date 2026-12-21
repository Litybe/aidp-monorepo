import type { FlowDecision, InboxEntry, InboxGroups, Ticket } from '../../api/types'
import { blockedReason, ticketNumber } from '../board/columns'
import { keyOf } from './items'

export type InboxFilter = 'all' | 'permissions' | 'pr' | 'blocked'

export type UnifiedInboxItem =
  | { id: string; category: 'permissions'; kind: 'question'; label: string; meta: string; entry: InboxEntry }
  | { id: string; category: 'pr'; kind: 'merge'; label: string; meta: string; decision: FlowDecision }
  | { id: string; category: 'blocked'; kind: 'budget' | 'decision'; label: string; meta: string; decision: FlowDecision }
  | { id: string; category: 'blocked'; kind: 'blocked'; label: string; meta: string; ticket: Ticket; reason: string | null }
  | { id: string; category: 'blocked'; kind: 'modelUpdate'; label: string; meta: string; entry: InboxEntry }
  | { id: string; category: 'blocked'; kind: 'other'; label: string; meta: string; entry: InboxEntry }

/** Flatten grouped inbox items into a single ordered queue: permissions/questions, PR merges, budget/decisions, blocked tickets, others. */
export function flattenInbox(groups: InboxGroups): UnifiedInboxItem[] {
  const items: UnifiedInboxItem[] = []
  for (const entry of groups.questions) {
    items.push({
      id: `q:${entry.sessionId ?? entry.fingerprint ?? entry.title}`,
      category: 'permissions',
      kind: 'question',
      label: entry.title,
      meta: entry.detail ?? (entry.sessionId ? `Session ${entry.sessionId}` : 'Session'),
      entry,
    })
  }
  for (const decision of groups.merges) {
    items.push({
      id: `m:${keyOf(decision)}`,
      category: 'pr',
      kind: 'merge',
      label: decision.entry.title,
      meta: `${decision.key} · ${decision.stepId}`,
      decision,
    })
  }
  for (const decision of groups.budget) {
    items.push({
      id: `b:${keyOf(decision)}`,
      category: 'blocked',
      kind: 'budget',
      label: decision.entry.title,
      meta: `${decision.key} · ${decision.stepId}`,
      decision,
    })
  }
  for (const decision of groups.decisions) {
    items.push({
      id: `d:${keyOf(decision)}`,
      category: 'blocked',
      kind: 'decision',
      label: decision.entry.title,
      meta: `${decision.key} · ${decision.stepId}`,
      decision,
    })
  }
  for (const ticket of groups.blocked) {
    const reason = blockedReason(ticket)
    items.push({
      id: `t:${ticket.key}`,
      category: 'blocked',
      kind: 'blocked',
      label: ticket.summary,
      meta: `${ticketNumber(ticket)}${reason ? ` · ${reason}` : ''}`,
      ticket,
      reason,
    })
  }
  for (const [index, entry] of groups.modelUpdates.entries()) {
    items.push({
      id: `mu:${entry.fingerprint ?? index}`,
      category: 'blocked',
      kind: 'modelUpdate',
      label: entry.title,
      meta: entry.detail ?? 'Nouveau modèle',
      entry,
    })
  }
  for (const [index, entry] of groups.others.entries()) {
    items.push({
      id: `o:${entry.fingerprint ?? `${entry.kind}-${index}`}`,
      category: 'blocked',
      kind: 'other',
      label: entry.title,
      meta: entry.detail ?? entry.kind,
      entry,
    })
  }
  return items
}

export function filterInboxItems(items: readonly UnifiedInboxItem[], filter: InboxFilter): UnifiedInboxItem[] {
  if (filter === 'all') return [...items]
  return items.filter((item) => item.category === filter)
}

export function countByCategory(items: readonly UnifiedInboxItem[]): Record<InboxFilter, number> {
  let permissions = 0
  let pr = 0
  let blocked = 0
  for (const item of items) {
    if (item.category === 'permissions') permissions++
    else if (item.category === 'pr') pr++
    else blocked++
  }
  return { all: items.length, permissions, pr, blocked }
}

export type InboxShortcutAction = 'next' | 'prev' | 'approve' | 'reject' | 'open' | null

/** Pure keyboard mapping for Inbox triage (A3): j/k navigate, a approve, r reject, Enter open. */
export function resolveInboxShortcut(
  event: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'altKey'>,
): InboxShortcutAction {
  if (event.ctrlKey || event.metaKey || event.altKey) return null
  const k = event.key.toLowerCase()
  if (k === 'j' || event.key === 'ArrowDown') return 'next'
  if (k === 'k' || event.key === 'ArrowUp') return 'prev'
  if (k === 'a') return 'approve'
  if (k === 'r') return 'reject'
  if (event.key === 'Enter') return 'open'
  return null
}
