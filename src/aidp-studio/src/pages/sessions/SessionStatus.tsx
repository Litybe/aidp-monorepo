import { Pill } from '../../components/ui/Pill'
import type { SessionActivity } from '../../api/generated/SessionActivity'
import type { SessionCi } from '../../api/generated/SessionCi'
import type { SessionGit } from '../../api/generated/SessionGit'
import type { SessionPr } from '../../api/generated/SessionPr'
import type { Tone } from '../../components/ui/classes'

/** Tone of the PR badge: muted draft/closed, danger failed/blocked, warn pending, ok otherwise. */
export function prTone(pr: SessionPr): Tone {
  if (pr.isDraft || pr.state === 'closed') return 'muted'
  if (pr.state === 'merged') return 'ok'
  if (pr.checks.verdict === 'failed' || pr.blocked || pr.mergeable === 'conflicting') return 'danger'
  return pr.checks.verdict === 'pending' ? 'warn' : 'ok'
}

export function prTitle(pr: SessionPr): string {
  const lines = [pr.title ?? '']
  if (pr.checks.failed.length > 0) lines.push(`Checks en échec : ${pr.checks.failed.join(', ')}`)
  if (pr.checks.pending > 0) lines.push(`${pr.checks.pending} check(s) en cours`)
  if (pr.blockedReason) lines.push(`Bloquée : ${pr.blockedReason}`)
  return lines.join('\n')
}

/** `PR #N` badge of the session branch, linking to GitHub. */
export function SessionPrBadge({ pr }: { pr: SessionPr }) {
  const badge = <Pill tone={prTone(pr)}>{`PR #${pr.number}${pr.isDraft ? ' (brouillon)' : ''}`}</Pill>
  return pr.url ? (
    <a href={pr.url} target="_blank" rel="noreferrer" title={prTitle(pr)} className="shrink-0">
      {badge}
    </a>
  ) : (
    <span title={prTitle(pr)} className="shrink-0">{badge}</span>
  )
}

const CI_TONE: Record<string, Tone> = { passed: 'ok', pending: 'warn', failed: 'danger' }
const CI_LABEL: Record<string, string> = { passed: 'CI ok', pending: 'CI en cours', failed: 'CI en échec' }

/** CI badge of the branch head (hidden without any run), linking to the run when GitHub gave one. */
export function SessionCiBadge({ ci }: { ci: SessionCi }) {
  if (!CI_LABEL[ci.verdict]) return null
  const title = ci.failed.length > 0 ? `Checks en échec : ${ci.failed.join(', ')}` : undefined
  const badge = <Pill tone={CI_TONE[ci.verdict] ?? 'muted'}>{CI_LABEL[ci.verdict]}</Pill>
  return ci.url ? (
    <a href={ci.url} target="_blank" rel="noreferrer" title={title} className="shrink-0">
      {badge}
    </a>
  ) : (
    <span title={title} className="shrink-0">{badge}</span>
  )
}

/** Branch (mono) and worktree marker of the session's `cwd`. */
export function SessionGitChips({ git }: { git: SessionGit }) {
  return (
    <p className="flex shrink-0 items-center gap-2 text-xs text-ink-faint">
      <span className="truncate font-mono" title={git.worktreeRoot ?? undefined}>{git.branch}</span>
      {git.isWorktree ? <span title={git.worktreeRoot ?? undefined}>worktree</span> : null}
    </p>
  )
}

/** `12 s` / `3 min 05 s` since `startedAt` (epoch ms). */
export function elapsedText(startedAt: number, now: number): string {
  const secs = Math.max(0, Math.floor((now - startedAt) / 1000))
  return secs < 60 ? `${secs} s` : `${Math.floor(secs / 60)} min ${String(secs % 60).padStart(2, '0')} s`
}

/** One line per running sub-agent and background run. */
export function activityLines(activity: SessionActivity, now: number): string[] {
  const agents = activity.subagents.map(
    (s) => `${s.parentId ? '  ' : ''}${s.label}${s.startedAt === null ? '' : ` · ${elapsedText(s.startedAt, now)}`}`,
  )
  const runs = activity.background.map((b) => `${b.label} (${b.status})${b.progress ? ` · ${b.progress}` : ''}`)
  return [...agents, ...runs]
}

/** `⚙ N` badge listing the running sub-agents and background runs; hidden when none. */
export function SessionActivityBadge({ activity, now }: { activity: SessionActivity | undefined; now: number }) {
  if (!activity || activity.total === 0) return null
  return (
    <details className="relative shrink-0">
      <summary className="cursor-pointer list-none" title="Sous-agents et tâches de fond actifs">
        <Pill tone="warn">{`⚙ ${activity.total}`}</Pill>
      </summary>
      <ul className="absolute right-0 z-20 mt-1 w-72 max-w-[80vw] space-y-1 rounded border border-line bg-surface p-2 text-xs text-ink shadow">
        {activityLines(activity, now).map((line, i) => (
          <li key={i} className="whitespace-pre-wrap break-words">{line}</li>
        ))}
      </ul>
    </details>
  )
}

const STATUS: Record<string, { label: string; tone: Tone }> = {
  queued: { label: 'en attente', tone: 'muted' },
  starting: { label: 'Démarrage', tone: 'warn' },
  running: { label: 'en cours', tone: 'accent' },
  waiting_user: { label: 'En attente de réponse', tone: 'warn' },
  cancelling: { label: 'Annulation…', tone: 'muted' },
  done: { label: 'terminée', tone: 'ok' },
  failed: { label: 'échec', tone: 'danger' },
  cancelled: { label: 'annulée', tone: 'muted' },
  orphaned: { label: 'interrompue', tone: 'warn' },
}

/** Daemon session status (`queued` | `starting` | `running` | `waiting_user` | `cancelling` | `done` | `failed` | `cancelled` | `orphaned`) as a pill. */
export function SessionStatusPill({ status }: { status: string }) {
  const known = STATUS[status]
  return (
    <Pill tone={known?.tone ?? 'muted'} dot>
      {known?.label ?? status}
    </Pill>
  )
}

const REMOTE_STATUS: Record<string, { label: string; tone: Tone }> = {
  starting: { label: 'démarrage', tone: 'warn' },
  running: { label: 'en ligne', tone: 'ok' },
  exited: { label: 'arrêtée', tone: 'muted' },
  failed: { label: 'échec', tone: 'danger' },
}

/** Remote Control session status (`starting` | `running` | `exited` | `failed`) as a pill. */
export function RemoteStatusPill({ status }: { status: string }) {
  const known = REMOTE_STATUS[status]
  return (
    <Pill tone={known?.tone ?? 'muted'} dot>
      {known?.label ?? status}
    </Pill>
  )
}
