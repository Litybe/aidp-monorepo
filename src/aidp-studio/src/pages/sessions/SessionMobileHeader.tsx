import { Button } from '../../components/ui/Button'
import { Link } from '@tanstack/react-router'
import { useState, type ReactNode } from 'react'
import type { SessionActivity } from '../../api/generated/SessionActivity'
import type { SessionGit } from '../../api/generated/SessionGit'
import type { SessionInfo } from '../../api/types'
import { ActionButton } from '../../components/ActionControls'
import { Icon } from '../../components/ui/Icon'
import { Popover } from '../../components/ui/Popover'
import { endQuestion, isResumable, sessionTitle } from './sessionList'
import { isCancellable, isLive } from './sessionState'
import { SessionActivityBadge, SessionCiBadge, SessionGitChips, SessionPrBadge, SessionStateDot } from './SessionStatus'
import { RenameSessionButton, SessionTitleInput } from './SessionTitleEditor'

const ROUND = 'flex size-10 shrink-0 items-center justify-center rounded-full bg-raised text-ink-muted transition-colors hover:text-ink aria-expanded:text-ink'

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
  onRename,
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
  onRename?: (title: string) => void
  agent: ReactNode
}) {
  const [editing, setEditing] = useState(false)
  const [editingFor, setEditingFor] = useState(session.id)
  if (editingFor !== session.id) {
    setEditingFor(session.id)
    setEditing(false)
  }
  const displayTitle = sessionTitle(session)
  const hasBadges = Boolean(git?.branch || git?.ci || git?.pr) || (activity?.total ?? 0) > 0
  return (
    <header className="relative flex shrink-0 items-center gap-2 px-2 py-1.5">
      <Link to="/sessions" className={ROUND} aria-label="Retour aux sessions" title="Retour aux sessions">
        <Icon name="chevronLeft" size={20} />
      </Link>
      {editing ? (
        <SessionTitleInput
          value={displayTitle}
          className="flex-1 text-base"
          onCommit={(title) => {
            setEditing(false)
            onRename?.(title)
          }}
          onCancel={() => setEditing(false)}
        />
      ) : (
        <div className="flex min-w-0 flex-1 items-center gap-1">
          <h1 className="min-w-0 truncate px-1 text-base leading-6 font-semibold text-ink">{displayTitle}</h1>
          {onRename ? <RenameSessionButton title={displayTitle} onClick={() => setEditing(true)} /> : null}
        </div>
      )}
      <SessionStateDot status={session.status} busy={busy} />
      <Popover
        label="Plus d’actions"
        panelLabel="Actions de la session"
        title="Plus d’actions"
        role="menu"
        align="right"
        className={ROUND}
        panelClass="w-64 p-1"
        trigger={<Icon name="dots" size={20} className="rotate-90" />}
      >
        {(close) => (
          <>
            {hasBadges ? (
              <div className="flex flex-wrap items-center gap-x-2 gap-y-2 border-b border-line px-2 py-2">
                {git?.branch ? <SessionGitChips git={git} /> : null}
                {git?.ci ? <SessionCiBadge ci={git.ci} /> : null}
                {git?.pr ? <SessionPrBadge pr={git.pr} /> : null}
                <SessionActivityBadge activity={activity} now={now} />
              </div>
            ) : null}
            <div className="border-b border-line px-2">{agent}</div>
            <Button
              role="menuitem"
              aria-pressed={panelOpen}
              aria-label="Panneau de session"
              variant="menu"
              className={`min-h-11 text-sm text-ink-muted ${panelOpen ? 'text-accent' : ''}`}
              onClick={() => {
                onTogglePanel()
                close()
              }}
            >
              <Icon name="panel" size={16} />
              Panneau
            </Button>
            {!isLive(session.status) && isResumable(session) ? (
              <Button
                role="menuitem"
                variant="menu"
                className="min-h-11 text-sm text-ink-muted"
                disabled={resuming}
                onClick={() => {
                  onResume()
                  close()
                }}
              >
                <Icon name="play" size={16} />
                Reprendre
              </Button>
            ) : null}
            {isCancellable(session.status) ? (
              <div role="none" className="p-1">
                <ActionButton
                  icon="power"
                  label="Terminer"
                  tone="quiet"
                  confirm={endQuestion(session)}
                  disabled={cancelling || session.status === 'cancelling'}
                  onRun={() => {
                    onCancel()
                    close()
                  }}
                />
              </div>
            ) : null}
          </>
        )}
      </Popover>
    </header>
  )
}
