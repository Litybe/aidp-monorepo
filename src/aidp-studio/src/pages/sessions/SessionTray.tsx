import { Button } from '../../components/ui/Button'
import { useId, useState } from 'react'
import type { SessionGit } from '../../api/generated/SessionGit'
import type { SessionChangedFile } from '../../api/f1queries'
import { Icon } from '../../components/ui/Icon'
import { SessionPrBadge } from './SessionStatus'
import { BackgroundPanel, SubagentsStatusPanel, type BackgroundRow, type SubagentControls, type SubagentRow } from './SubagentsStatusPanel'

const sum = (files: readonly SessionChangedFile[], key: 'insertions' | 'deletions'): number => files.reduce((total, file) => total + (file[key] ?? 0), 0)

/** The strip above the composer: running sub-agents, background tasks, then branch, worktree, PR and diff size. Collapsible. */
export function SessionTray({
  git,
  cwd,
  files,
  subagents,
  background,
  sessionId,
  now,
  onSteer,
  onStop,
  onOpenSubagent,
}: {
  git: SessionGit | undefined
  cwd: string | undefined
  files: readonly SessionChangedFile[]
  subagents: readonly SubagentRow[]
  background: readonly BackgroundRow[]
  sessionId: string
  now: number
  onOpenSubagent?: ((id: string) => void) | undefined
} & SubagentControls) {
  const [open, setOpen] = useState(true)
  const body = useId()
  const hasWork = subagents.length > 0 || background.length > 0
  if (!git?.branch && !hasWork) return null
  const added = sum(files, 'insertions')
  const removed = sum(files, 'deletions')
  const path = git?.worktreeRoot ?? cwd ?? null
  return (
    <div className="shrink-0 px-4 pt-1 min-[900px]:px-5">
      <section aria-label="Bandeau de session" className="mx-auto w-full max-w-[1100px] overflow-hidden rounded-card border border-line bg-card text-xs">
        {open && hasWork ? (
          <div id={body} className="border-b border-line">
            <SubagentsStatusPanel rows={subagents} sessionId={sessionId} now={now} onSteer={onSteer} onStop={onStop} onOpen={onOpenSubagent} />
            <BackgroundPanel rows={background} />
          </div>
        ) : null}
        <div className="flex min-h-9 items-center gap-2 px-2 text-ink-muted pointer-coarse:min-h-11">
          {hasWork ? (
            <Button variant="icon" size="sm" aria-label={open ? 'Replier le bandeau' : 'Déplier le bandeau'} title={open ? 'Replier' : 'Déplier'} aria-expanded={open} aria-controls={body} onClick={() => setOpen(!open)}>
              <Icon name="chevronDown" size={14} className={`transition-transform duration-120 ${open ? '' : '-rotate-90'}`} />
            </Button>
          ) : null}
          {git?.branch ? (
            <>
              <Icon name="branch" size={14} className="shrink-0" />
              <b className="shrink-0 font-mono font-medium text-ink">{git.branch}</b>
              {git.ahead ? <span className="shrink-0 font-mono text-ink-muted" title="Commits en avance">↑{git.ahead}</span> : null}
              {git.behind ? <span className="shrink-0 font-mono text-ink-muted" title="Commits en retard">↓{git.behind}</span> : null}
              {path ? <span className="min-w-0 flex-1 truncate font-mono text-ink-faint" title={path}>{path}</span> : <span className="flex-1" />}
              {git.pr ? <SessionPrBadge pr={git.pr} /> : null}
              {added + removed > 0 ? (
                <span className="shrink-0 font-mono tabular-nums" aria-label={`${added} ajouts, ${removed} suppressions`}>
                  <span className="text-ok">+{added}</span> <span className="text-err">−{removed}</span>
                </span>
              ) : null}
            </>
          ) : (
            <span className="min-w-0 flex-1 truncate">Activité de la session</span>
          )}
        </div>
      </section>
    </div>
  )
}
