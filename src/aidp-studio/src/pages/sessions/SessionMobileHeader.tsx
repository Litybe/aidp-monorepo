import { Link } from '@tanstack/react-router'
import { useEffect, useRef, useState, type ReactNode } from 'react'
import type { SessionActivity } from '../../api/generated/SessionActivity'
import type { SessionGit } from '../../api/generated/SessionGit'
import type { SessionInfo } from '../../api/types'
import { ActionButton } from '../../components/ActionControls'
import { Icon } from '../../components/ui/Icon'
import { isCancellable, isLive } from './sessionState'
import { SessionActivityBadge, SessionCiBadge, SessionGitChips, SessionPrBadge, SessionStateDot } from './SessionStatus'

const ROUND = 'flex size-10 shrink-0 items-center justify-center rounded-full bg-raised text-ink-muted transition-colors hover:text-ink aria-expanded:text-ink'
const ITEM = 'flex min-h-11 w-full items-center gap-2 rounded-md px-2 text-left text-sm text-ink-muted hover:bg-accent/10 hover:text-ink'

/** Phone header, one line: round back button, truncated title, round state indicator, ⋮ menu holding every other action. */
export function SessionMobileHeader({
  session,
  git,
  activity,
  now,
  busy,
  panelOpen,
  onTogglePanel,
  onResume,
  resuming,
  onCancel,
  cancelling,
  agent,
}: {
  session: SessionInfo
  git: SessionGit | undefined
  activity: SessionActivity | undefined
  now: number
  busy: boolean
  panelOpen: boolean
  onTogglePanel: () => void
  onResume: () => void
  resuming: boolean
  onCancel: () => void
  cancelling: boolean
  agent: ReactNode
}) {
  const [open, setOpen] = useState(false)
  const root = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    const onDown = (event: Event) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false)
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setOpen(false)
    }
    document.addEventListener('pointerdown', onDown)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('pointerdown', onDown)
      document.removeEventListener('keydown', onKey)
    }
  }, [open])
  const hasBadges = Boolean(git?.branch || git?.ci || git?.pr) || (activity?.total ?? 0) > 0
  return (
    <header className="relative flex shrink-0 items-center gap-2 px-2 py-1.5">
      <Link to="/sessions" className={ROUND} aria-label="Retour aux sessions" title="Retour aux sessions">
        <Icon name="chevronLeft" size={20} />
      </Link>
      <h1 className="min-w-0 flex-1 truncate px-1 text-base leading-6 font-semibold text-ink">{session.title || session.id}</h1>
      <SessionStateDot status={session.status} busy={busy} />
      <div ref={root} className="relative shrink-0">
        <button type="button" className={ROUND} aria-label="Plus d’actions" title="Plus d’actions" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen((value) => !value)}>
          <Icon name="dots" size={20} className="rotate-90" />
        </button>
        {open ? (
          <div role="menu" aria-label="Actions de la session" className="absolute top-full right-0 z-40 mt-1 w-64 max-w-[calc(100vw-1rem)] rounded-card border border-line-strong bg-card p-1 shadow-[var(--shadow-popover)]">
            {hasBadges ? (
              <div className="flex flex-wrap items-center gap-x-2 gap-y-2 border-b border-line px-2 py-2">
                {git?.branch ? <SessionGitChips git={git} /> : null}
                {git?.ci ? <SessionCiBadge ci={git.ci} /> : null}
                {git?.pr ? <SessionPrBadge pr={git.pr} /> : null}
                <SessionActivityBadge activity={activity} now={now} />
              </div>
            ) : null}
            <div className="border-b border-line px-2">{agent}</div>
            <button
              type="button"
              role="menuitem"
              aria-pressed={panelOpen}
              aria-label="Panneau de session"
              className={`${ITEM} ${panelOpen ? 'text-accent' : ''}`}
              onClick={() => {
                onTogglePanel()
                setOpen(false)
              }}
            >
              <Icon name="panel" size={16} />
              Panneau
            </button>
            {!isLive(session.status) && session.origin?.kind === 'studio-chat' ? (
              <button
                type="button"
                role="menuitem"
                className={ITEM}
                disabled={resuming}
                onClick={() => {
                  onResume()
                  setOpen(false)
                }}
              >
                <Icon name="play" size={16} />
                Reprendre
              </button>
            ) : null}
            {isCancellable(session.status) ? (
              <div role="none" className="p-1">
                <ActionButton
                  icon="power"
                  label="Terminer"
                  tone="quiet"
                  confirm="Terminer cette session ?"
                  disabled={cancelling || session.status === 'cancelling'}
                  onRun={() => {
                    onCancel()
                    setOpen(false)
                  }}
                />
              </div>
            ) : null}
          </div>
        ) : null}
      </div>
    </header>
  )
}
