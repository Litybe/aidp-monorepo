import { Button } from './ui/Button'
import { apiBase } from '../api/base'
import { useConnection } from '../realtime/context'
import type { ConnectionPhase, ConnectionState } from '../realtime/events'
import { StatusDot, type DotTone } from './StatusDot'
import { useRetryUpdateDownload, useUpdateStatus } from '../api/update'

const PHASE: Record<ConnectionPhase, { tone: DotTone; label: string }> = {
  connecting: { tone: 'muted', label: 'connexion…' },
  open: { tone: 'ok', label: 'Daemon actif' },
  reconnecting: { tone: 'warn', label: 'reconnexion…' },
  unreachable: { tone: 'danger', label: 'daemon injoignable' },
}

const selectPhase = (state: ConnectionState) => state.phase

function daemonPort(): string {
  const base = apiBase()
  if (!base.startsWith('http')) return ''
  try {
    return new URL(base).port
  } catch {
    return ''
  }
}

/** Discreet manual check: the daemon forces the release check, the banner takes over when a version is found. */
function UpdateCheck() {
  const status = useUpdateStatus().data
  const check = useRetryUpdateDownload()
  const searching = check.isPending || status?.state === 'downloading'
  let label = 'Vérifier les mises à jour'
  if (searching) label = 'Recherche…'
  else if (check.error) label = `Échec : ${check.error.message}`
  else if (check.isSuccess && status && !status.available && status.state === 'idle') label = 'À jour'
  return (
    <Button
      variant="bare"
      className={`truncate text-left text-[11px] hover:text-ink ${check.error ? 'text-err' : 'text-ink-faint'}`}
      disabled={searching}
      data-testid="update-check"
      onClick={() => check.mutate()}
    >
      {label}
    </Button>
  )
}

/** State of the SSE stream to the daemon: the realtime link and the daemon's health in one dot. */
export function DaemonIndicator({ className = '' }: { className?: string }) {
  const phase = useConnection(selectPhase)
  const { tone, label } = PHASE[phase]
  const port = phase === 'open' ? daemonPort() : ''
  const current = useUpdateStatus().data?.current
  return (
    <span className={`flex items-center gap-2 ${className}`} data-testid="daemon-indicator" data-phase={phase}>
      <StatusDot tone={tone} />
      <span className="truncate text-ink-muted">{label}</span>
      {current ? <span className="ml-auto font-mono text-[11px] text-ink-faint">v{current}</span> : null}
      {port ? <span className={`${current ? '' : 'ml-auto '}font-mono text-[11px] text-ink-faint`}>:{port}</span> : null}
      <UpdateCheck />
    </span>
  )
}
