import type { UnityConsoleEntry } from '../../api/generated/UnityConsoleEntry'

const DRAFT_PREFIX = 'aidp.composerDraft:'

export function composerDraftKey(sessionId: string): string {
  return `${DRAFT_PREFIX}${sessionId}`
}

/** Formats a Unity console entry into a markdown snippet for an agent composer. */
export function formatConsoleErrorForAgent(entry: UnityConsoleEntry): string {
  const level = entry.level === 'error' ? 'Erreur Unity' : entry.level === 'warning' ? 'Avertissement Unity' : 'Log Unity'
  const location = entry.file ? `${entry.file}${entry.line != null ? `:${entry.line}` : ''}` : null
  const header = location ? `${level} (${location})` : level
  const parts = [`${header} : ${entry.message}`]
  if (entry.stack) parts.push(['```', entry.stack, '```'].join('\n'))
  return parts.join('\n')
}

/** Stores a formatted snippet in sessionStorage for `sessionId` without sending it. */
export function queueComposerDraft(sessionId: string, snippet: string): void {
  const key = composerDraftKey(sessionId)
  const existing = window.sessionStorage.getItem(key)
  const next = existing && existing.trim() !== '' ? `${existing.trimEnd()}\n\n${snippet}` : snippet
  window.sessionStorage.setItem(key, next)
}

/** Reads (without clearing: idempotent under StrictMode) the pending composer draft for `sessionId`. */
export function readComposerDraft(sessionId: string): string | null {
  try {
    return window.sessionStorage.getItem(composerDraftKey(sessionId))
  } catch {
    return null
  }
}

export function clearComposerDraft(sessionId: string): void {
  try {
    window.sessionStorage.removeItem(composerDraftKey(sessionId))
  } catch {
    // Blocked storage: nothing to clear.
  }
}
