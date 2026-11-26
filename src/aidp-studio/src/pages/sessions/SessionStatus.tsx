import { Pill } from '../../components/ui/Pill'
import type { Tone } from '../../components/ui/classes'

const STATUS: Record<string, { label: string; tone: Tone }> = {
  queued: { label: 'en attente', tone: 'muted' },
  running: { label: 'en cours', tone: 'accent' },
  done: { label: 'terminée', tone: 'ok' },
  failed: { label: 'échec', tone: 'danger' },
  cancelled: { label: 'annulée', tone: 'muted' },
  orphaned: { label: 'interrompue', tone: 'warn' },
}

/** Daemon session status (`running` | `done` | `failed` | `cancelled` | `orphaned`) as a pill. */
export function SessionStatusPill({ status }: { status: string }) {
  const known = STATUS[status]
  return (
    <Pill tone={known?.tone ?? 'muted'} dot>
      {known?.label ?? status}
    </Pill>
  )
}
