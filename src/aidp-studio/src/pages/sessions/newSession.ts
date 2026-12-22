/** Draft key of the new conversation page (`queueComposerDraft` prefills it). */
export const NEW_SESSION_DRAFT = 'new'

const pad = (n: number) => String(n).padStart(2, '0')

/** `session/yyyyMMdd-HHmmss`, the branch of a session worktree; the seconds keep two launches apart. */
export function sessionBranch(now = new Date()): string {
  return `session/${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`
}
