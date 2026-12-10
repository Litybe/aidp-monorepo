import { Pill } from '../../components/ui/Pill'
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
