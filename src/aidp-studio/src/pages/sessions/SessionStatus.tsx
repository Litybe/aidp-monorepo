import type { ReactNode } from 'react'
import { Icon, type IconName } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'
import type { SessionActivity } from '../../api/generated/SessionActivity'
import type { SessionCi } from '../../api/generated/SessionCi'
import type { SessionGit } from '../../api/generated/SessionGit'
import type { SessionPr } from '../../api/generated/SessionPr'
import { PILL, type Tone } from '../../components/ui/classes'
import { useChangeCount } from '../../lib/useChangeCount'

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

type ChipTone = 'neutral' | 'ok' | 'err' | 'run' | 'merged'

const CHIP =
  "relative inline-flex h-5 shrink-0 items-center gap-1 rounded-xs border border-line px-1.5 font-mono text-[11px] leading-none font-medium whitespace-nowrap transition-colors duration-120 after:absolute after:-inset-x-1 after:-inset-y-3 after:content-[''] hover:border-line-strong"
const CHIP_TONE: Record<ChipTone, string> = {
  neutral: 'text-ink-muted',
  ok: 'text-ok',
  err: 'text-err',
  run: 'text-accent',
  merged: 'text-ink-muted',
}

/** A 20 px badge of the header (branch, CI, PR, sub-agents): outline, icon and text, a link when it has a url. */
function Chip({ tone = 'neutral', icon, url, title, pulse = false, children }: { tone?: ChipTone; icon: IconName; url?: string | null | undefined; title?: string | undefined; pulse?: boolean; children: ReactNode }) {
  const className = `${CHIP} ${CHIP_TONE[tone]}`
  const body = (
    <>
      <Icon name={icon} size={12} className={pulse ? 'animate-pulse' : ''} />
      {children}
    </>
  )
  return url ? (
    <a href={url} target="_blank" rel="noreferrer" title={title} className={className}>
      {body}
    </a>
  ) : (
    <span title={title} className={className}>
      {body}
    </span>
  )
}

const PR_STATE: Record<string, string> = { open: 'ouverte', merged: 'fusionnée', closed: 'fermée' }

/** `PR #N ouverte` badge of the session branch, linking to GitHub; merged is violet, closed red, the rest neutral. */
export function SessionPrBadge({ pr }: { pr: SessionPr }) {
  const state = pr.isDraft ? 'brouillon' : (PR_STATE[pr.state] ?? '')
  const tone: ChipTone = pr.state === 'merged' ? 'merged' : pr.state === 'closed' ? 'err' : 'neutral'
  return (
    <Chip tone={tone} icon="pr" url={pr.url} title={prTitle(pr)}>
      <span>
        PR <span className="tabular-nums">#{pr.number}</span>
      </span>
      {state ? <span>{state}</span> : null}
    </Chip>
  )
}

const CI_VIEW: Record<string, { tone: ChipTone; icon: IconName; label: string }> = {
  passed: { tone: 'ok', icon: 'check', label: 'CI ok' },
  pending: { tone: 'run', icon: 'bolt', label: 'CI en cours' },
  failed: { tone: 'err', icon: 'x', label: 'CI en échec' },
}

/** CI badge of the branch head (hidden without any run), linking to the run when GitHub gave one. */
export function SessionCiBadge({ ci }: { ci: SessionCi }) {
  const view = CI_VIEW[ci.verdict]
  if (!view) return null
  const title = ci.failed.length > 0 ? `Checks en échec : ${ci.failed.join(', ')}` : ci.pending > 0 ? `${ci.pending} check(s) en cours` : undefined
  return (
    <Chip tone={view.tone} icon={view.icon} url={ci.url} title={title} pulse={ci.verdict === 'pending'}>
      {view.label}
    </Chip>
  )
}

/** Branch (mono) and worktree marker of the session's `cwd`. */
export function SessionGitChips({ git }: { git: SessionGit }) {
  return (
    <>
      <Chip icon="branch" title={git.worktreeRoot ?? undefined}>
        {git.branch}
      </Chip>
      {git.isWorktree ? (
        <span role="img" aria-label={`Worktree : ${git.worktreeRoot ?? ''}`} title={git.worktreeRoot ?? 'worktree'} className="inline-flex size-5 items-center justify-center text-ink-faint">
          <Icon name="worktree" size={14} />
        </span>
      ) : null}
    </>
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
    (s) => `${s.parentId ? '  ' : ''}${s.label}${s.model ? ` · ${s.model}` : ''}${s.effort ? ` (${s.effort})` : ''}${s.startedAt === null ? '' : ` · ${elapsedText(s.startedAt, now)}`}`,
  )
  const runs = activity.background.map((b) => `${b.label} (${b.status})${b.progress ? ` · ${b.progress}` : ''}`)
  return [...agents, ...runs]
}

/** `N sous-agents` badge listing the running sub-agents and background runs; hidden when none. */
export function SessionActivityBadge({ activity, now }: { activity: SessionActivity | undefined; now: number }) {
  if (!activity || activity.total === 0) return null
  return (
    <details className="relative shrink-0">
      <summary className="cursor-pointer list-none [&::-webkit-details-marker]:hidden" title="Sous-agents et tâches de fond actifs">
        <Chip tone="run" icon="bot">
          <span className="tabular-nums">{activity.total}</span> en cours
          <Icon name="chevronDown" size={12} />
        </Chip>
      </summary>
      <ul className="absolute left-0 z-20 mt-1.5 w-80 max-w-[80vw] space-y-1 rounded-card border border-line-strong bg-raised p-2 text-xs text-ink shadow-[var(--shadow-popover)]">
        {activityLines(activity, now).map((line, i) => (
          <li key={i} className="break-words whitespace-pre-wrap">
            {line}
          </li>
        ))}
      </ul>
    </details>
  )
}

type StateView = { label: string; cls: string; live: boolean; pillCls?: string }

const STATE_VIEW: Record<string, StateView> = {
  queued: { label: 'En attente', cls: 'text-ss-queued', live: false },
  starting: { label: 'Démarrage', cls: 'text-ss-starting', live: true },
  running: { label: 'En cours', cls: 'text-ss-running', live: true },
  waiting_user: { label: 'En attente de réponse', cls: 'text-ss-waiting', live: true, pillCls: 'rounded-full bg-ss-waiting/15 px-1.5 py-0.5' },
  idle: { label: 'Inactif', cls: 'text-ink-muted', live: false },
  cancelling: { label: 'Annulation…', cls: 'text-ss-cancelling', live: true },
  done: { label: 'Terminée', cls: 'text-ss-done', live: false },
  failed: { label: 'Échec', cls: 'text-ss-failed', live: false },
  cancelled: { label: 'Annulée', cls: 'text-ss-cancelled', live: false },
  orphaned: { label: 'Interrompue', cls: 'text-ss-orphaned', live: false },
  // Remote sessions only.
  exited: { label: 'Terminée', cls: 'text-ink-muted', live: false },
}

/** The session state as a word, with its colour class and whether it is live. */
export function sessionStateView(status: string): StateView {
  return STATE_VIEW[status] ?? { label: status, cls: 'text-ink-muted', live: false }
}

const CALLS_THE_EYE = new Set(['waiting_user', 'idle', 'done', 'failed'])

/** One ring around the dot when the session starts waiting or ends; its parent is `relative`. */
export function StatusPing({ status }: { status: string }) {
  const changes = useChangeCount(status)
  if (changes === 0 || !CALLS_THE_EYE.has(status)) return null
  return <span key={changes} aria-hidden="true" className="anim-ping pointer-events-none absolute inset-0 rounded-full border-[1.5px] border-current opacity-0" />
}

/** The session state in the conversation header: a dot (pulsing while live) and the word, never the colour alone. */
export function SessionStateLabel({ status }: { status: string }) {
  const view = sessionStateView(status)
  return (
    <span role="status" title={view.label} className={`inline-flex size-7 items-center justify-center ${view.cls}`}>
      <span aria-hidden="true" className={`relative size-2 rounded-full bg-current ${view.live ? 'animate-pulse' : ''}`}><StatusPing status={status} /></span>
      <span className="sr-only">{view.label}</span>
    </span>
  )
}

/** Phone header: the state as one round indicator (spinner while the agent works, coloured dot otherwise); the label is its title. */
export function SessionStateDot({ status, busy }: { status: string; busy: boolean }) {
  const view = sessionStateView(status)
  return (
    <span role="status" aria-label={view.label} title={view.label} className={`flex size-10 shrink-0 items-center justify-center rounded-full bg-raised ${view.cls}`}>
      {busy ? (
        <span aria-hidden="true" className="size-4 animate-spin rounded-full border-2 border-line-strong border-t-current" />
      ) : (
        <span aria-hidden="true" className={`size-2.5 rounded-full bg-current ${view.live ? 'animate-pulse' : ''}`} />
      )}
    </span>
  )
}

/** Daemon session status (`queued` | `starting` | `running` | `waiting_user` | `cancelling` | `idle` | `done` | `failed` | `cancelled` | `orphaned`) as a pill. */
export function SessionStatusPill({ status }: { status: string }) {
  const view = sessionStateView(status)
  return (
    <span className={`${PILL} ${view.cls} ${view.pillCls ?? ''}`}>
      <span aria-hidden="true" className={`relative size-1.5 rounded-full bg-current ${view.live ? 'animate-pulse' : ''}`}><StatusPing status={status} /></span>
      {view.label}
    </span>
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
