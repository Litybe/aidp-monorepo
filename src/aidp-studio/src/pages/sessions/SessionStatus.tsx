import { Pill } from '../../components/ui/Pill'
import type { Tone } from '../../components/ui/classes'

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
