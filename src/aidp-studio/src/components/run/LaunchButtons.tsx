import { Button } from '../ui/Button'
import { lazy, Suspense, useState } from 'react'
import type { Ticket } from '../../api/types'
import { Icon } from '../ui/Icon'

const TicketRunDialog = lazy(() => import('./TicketRunDialog'))
const GlobalRunDialog = lazy(() => import('./GlobalRunDialog'))

/** « Lancer… » on an issue: opens the run dialog (loaded on first use). */
export function LaunchRunButton({ ticket, label = 'Lancer…' }: { ticket: Ticket; label?: string }) {
  const [open, setOpen] = useState(false)
  return (
    <>
      <Button onClick={() => setOpen(true)}>
        <Icon name="play" size={12} />
        {label}
      </Button>
      {open ? (
        <Suspense fallback={null}>
          <TicketRunDialog ticket={ticket} onClose={() => setOpen(false)} />
        </Suspense>
      ) : null}
    </>
  )
}

/** « Nouveau run » of the top bar (icon only on the phone). */
export function NewRunButton({ compact = false }: { compact?: boolean }) {
  const [open, setOpen] = useState(false)
  return (
    <>
      <Button
        variant="primary"
        className={compact ? 'size-9 px-0 pointer-coarse:size-11' : ''}
        onClick={() => setOpen(true)}
        aria-label={compact ? 'Nouveau run' : undefined}
        title={compact ? 'Nouveau run' : undefined}
      >
        <Icon name="plus" size={14} />
        {compact ? null : 'Nouveau run'}
      </Button>
      {open ? (
        <Suspense fallback={null}>
          <GlobalRunDialog onClose={() => setOpen(false)} />
        </Suspense>
      ) : null}
    </>
  )
}
