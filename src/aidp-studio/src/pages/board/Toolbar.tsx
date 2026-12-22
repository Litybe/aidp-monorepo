import { Button } from '../../components/ui/Button'
import { useState } from 'react'
import { apiPost } from '../../api/http'
import { routes, useApiAction } from '../../api/actions'
import { useDispatcherPaused } from '../../api/queries'
import { ActionButton, FeedbackLine } from '../../components/ActionControls'
import { DispatcherIndicator } from '../../components/DispatcherIndicator'
import { NewRunButton } from '../../components/run/LaunchButtons'
import { isKind, type Kind } from './columns'

/** Global board actions: Sync GitHub, dispatcher pause/resume, and « Nouveau run » on request. */
export function Toolbar({ withNewRun = false, showDispatcher = true }: { withNewRun?: boolean; showDispatcher?: boolean }) {
  const paused = useDispatcherPaused()
  const sync = useApiAction(() => apiPost(routes.ticketsSync))
  const dispatcher = useApiAction((verb: 'pause' | 'resume') => apiPost(routes.dispatcher(verb), verb === 'pause' ? { paused: true } : undefined))
  const tick = useApiAction(() => apiPost(routes.dispatcherTick))
  return (
    <div className="flex flex-wrap items-center gap-2">
      <ActionButton label="Sync GitHub" icon="github" onRun={() => sync.run()} />
      <ActionButton
        label={paused ? 'Reprendre le dispatcher' : 'Pause du dispatcher'}
        icon={paused ? 'play' : 'pause'}
        tone={paused ? 'primary' : 'neutral'}
        onRun={() => dispatcher.run(paused ? 'resume' : 'pause')}
      />
      {showDispatcher ? <DispatcherIndicator onClick={() => dispatcher.run(paused ? 'resume' : 'pause')} /> : null}
      <ActionButton label="Lancer un passage" icon="refresh" onRun={() => tick.run()} />
      {withNewRun ? <NewRunButton /> : null}
      <FeedbackLine feedback={sync.feedback} />
      <FeedbackLine feedback={dispatcher.feedback} />
      <FeedbackLine feedback={tick.feedback} />
    </div>
  )
}

const KIND_KEY = 'aidp.board.kind'
const KINDS: readonly { id: Kind; label: string }[] = [
  { id: 'all', label: 'Tous' },
  { id: 'dev', label: 'Dev' },
  { id: 'bug', label: 'Bugs' },
]

/** « Tous / Dev / Bugs », remembered in localStorage (which may be missing or throw). */
export function useStoredKind(): [Kind, (kind: Kind) => void] {
  const [kind, setKind] = useState<Kind>(() => {
    try {
      const stored = localStorage.getItem(KIND_KEY)
      return isKind(stored) ? stored : 'all'
    } catch {
      return 'all'
    }
  })
  const choose = (next: Kind) => {
    setKind(next)
    try {
      localStorage.setItem(KIND_KEY, next)
    } catch {
      // Private window or blocked storage: the choice just is not kept.
    }
  }
  return [kind, choose]
}

export function KindFilter({ value, counts, onChange }: { value: Kind; counts: Record<Kind, number>; onChange: (kind: Kind) => void }) {
  return (
    <div role="group" aria-label="Type de ticket" className="inline-flex h-7 overflow-hidden rounded-sm border border-line-strong bg-card text-[12.5px] max-sm:h-auto">
      {KINDS.map((kind, idx) => (
        <Button
          variant="bare"
          key={kind.id}
          aria-pressed={value === kind.id}
          className={`px-2.5 max-sm:min-h-11 ${idx > 0 ? 'border-l border-line-strong' : ''} ${value === kind.id ? 'bg-raised font-semibold text-ink' : 'text-ink-muted hover:bg-raised/60 hover:text-ink'}`}
          onClick={() => onChange(kind.id)}
        >
          {kind.label} <span className="font-sans text-[11px] text-ink-faint tabular-nums">{counts[kind.id]}</span>
        </Button>
      ))}
    </div>
  )
}
