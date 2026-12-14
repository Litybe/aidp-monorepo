import { Link } from '@tanstack/react-router'
import { useEffect, useState, type ReactNode } from 'react'
import type { SessionActivity } from '../../api/generated/SessionActivity'
import type { SessionGit } from '../../api/generated/SessionGit'
import type { SessionChangedFile } from '../../api/f1queries'
import type { StreamLine } from '../../api/types'
import { Icon } from '../../components/ui/Icon'
import { SBTN_ICON } from '../../components/ui/classes'
import { ChatImage } from './ChatImage'
import { prRepoFromUrl } from '../diff/diffModel'
import { activityLines, SessionCiBadge, SessionPrBadge } from './SessionStatus'

const STORAGE_KEY = 'aidp.sessionPanel'

/** Open/closed state of the side panel, kept in localStorage. */
export function useSidePanelOpen(): [boolean, () => void] {
  const [open, setOpen] = useState(() => window.localStorage.getItem(STORAGE_KEY) !== 'closed')
  useEffect(() => {
    window.localStorage.setItem(STORAGE_KEY, open ? 'open' : 'closed')
  }, [open])
  return [open, () => setOpen((value) => !value)]
}

/** The header button that toggles the side panel (inline >= 1280px, drawer below). */
export function SidePanelToggle({ open, onToggle }: { open: boolean; onToggle: () => void }) {
  return (
    <button type="button" className={`${SBTN_ICON} ${open ? 'text-accent' : ''}`} aria-label="Panneau de session" aria-pressed={open} title="Panneau de session" onClick={onToggle}>
      <Icon name="panel" size={16} />
    </button>
  )
}

function Section({ title, count, children }: { title: string; count?: number; children: ReactNode }) {
  return (
    <details open className="border-b border-line px-3 py-2">
      <summary className="flex min-h-6 cursor-pointer items-center gap-2 text-xs font-medium text-ink-muted">
        {title}
        {count === undefined ? null : <span className="tabular-nums text-ink-faint">{count}</span>}
      </summary>
      <div className="mt-1.5 text-xs text-ink-soft">{children}</div>
    </details>
  )
}

const NONE = <p className="text-ink-faint">Rien</p>

const sign = (value: number | undefined, mark: string) => (value ? `${mark}${value}` : null)

/** Right panel of a session: git and CI, activity, images, changed files. Inline >= 1280px, drawer below. */
export function SessionSidePanel({
  git,
  activity,
  now,
  lines,
  files,
  todos,
  sessionId,
  drawer = false,
  onClose,
}: {
  git: SessionGit | undefined
  activity: SessionActivity | undefined
  now: number
  lines: readonly StreamLine[]
  files: readonly SessionChangedFile[]
  todos?: readonly { content: string; status: string }[] | undefined
  sessionId: string
  drawer?: boolean
  onClose?: () => void
}) {
  const images = [...new Set(lines.filter((line) => line.kind === 'image').map((line) => line.text))]
  const running = activity ? activityLines(activity, now) : []
  const pr = git?.pr
  useEffect(() => {
    if (!drawer || !onClose) return
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [drawer, onClose])
  const sections = (
    <>
      {todos && todos.length > 0 ? (
        <Section title="Plan" count={todos.filter((t) => t.status === 'completed').length}>
          <ul className="max-h-48 space-y-1 overflow-auto" aria-label="Plan de l'agent">
            {todos.map((todo, index) => (
              <li key={index} className={todo.status === 'completed' ? 'text-ink-faint line-through' : ''}>
                {todo.status === 'completed' ? '☑' : todo.status === 'in_progress' ? '▶' : '☐'} {todo.content}
              </li>
            ))}
          </ul>
        </Section>
      ) : null}
      <Section title="Git">
        {git?.branch ? (
          <div className="space-y-1.5">
            <p className="font-mono break-all text-ink">{git.branch}</p>
            {git.isWorktree ? <p className="break-all text-ink-faint">Worktree : {git.worktreeRoot}</p> : null}
            <div className="flex flex-wrap items-center gap-2">
              {git.ci ? <SessionCiBadge ci={git.ci} /> : null}
              {pr ? <SessionPrBadge pr={pr} /> : null}
            </div>
            {git.ci && git.ci.failed.length > 0 ? <p className="text-err">Échec : {git.ci.failed.join(', ')}</p> : null}
            {pr?.blocked ? <p className="text-err">Bloquée : {pr.blockedReason ?? pr.mergeStateStatus}</p> : pr?.state === 'open' ? <p className="text-ink-faint">Mergeable : {pr.mergeable}</p> : null}
          </div>
        ) : (
          NONE
        )}
      </Section>
      <Section title="Activité" count={activity?.total ?? 0}>
        {running.length > 0 ? (
          <ul className="space-y-1">
            {running.map((line, index) => (
              <li key={index} className="break-words whitespace-pre-wrap">
                {line}
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-ink-faint">Rien en cours</p>
        )}
      </Section>
      <Section title="Images" count={images.length}>
        {images.length > 0 ? (
          <div className="grid grid-cols-2 gap-2 [&_img]:max-h-32 [&_img]:max-w-full">
            {images.map((path) => (
              <ChatImage key={path} sessionId={sessionId} path={path} />
            ))}
          </div>
        ) : (
          NONE
        )}
      </Section>
      <Section title="Fichiers modifiés" count={files.length}>
        {files.length > 0 ? (
          <div className="space-y-1.5">
            <ul className="space-y-0.5 font-mono">
              {files.map((file) => (
                <li key={file.path} title={file.path}>
                  <Link
                    to="/diff"
                    search={{
                      sessionId,
                      file: file.path,
                      ...(pr?.number && prRepoFromUrl(pr.url) ? { repo: prRepoFromUrl(pr.url) ?? undefined, number: pr.number } : {}),
                    }}
                    className="flex items-baseline gap-2 rounded-xs px-1 py-0.5 hover:bg-raised"
                  >
                    <span className="min-w-0 flex-1 truncate text-ink">{file.path}</span>
                    {sign(file.insertions, '+') ? <span className="text-ok tabular-nums">{sign(file.insertions, '+')}</span> : null}
                    {sign(file.deletions, '−') ? <span className="text-err tabular-nums">{sign(file.deletions, '−')}</span> : null}
                  </Link>
                </li>
              ))}
            </ul>
            <Link
              to="/diff"
              search={{
                sessionId,
                ...(pr?.number && prRepoFromUrl(pr.url) ? { repo: prRepoFromUrl(pr.url) ?? undefined, number: pr.number } : {}),
              }}
              className="inline-flex items-center gap-1 text-xs text-accent hover:underline"
            >
              <Icon name="pr" size={12} />
              Voir le diff complet
            </Link>
          </div>
        ) : (
          NONE
        )}
      </Section>
    </>
  )
  if (drawer) {
    return (
      <div
        className="fixed inset-0 z-40 flex justify-end bg-[var(--color-scrim)]"
        onMouseDown={(event) => event.target === event.currentTarget && onClose?.()}
      >
        <aside
          role="dialog"
          aria-modal="true"
          aria-label="Panneau de session"
          className="flex h-full w-[340px] max-w-[92vw] flex-col border-l border-line-strong bg-panel shadow-[var(--shadow-popover)]"
        >
          <div className="flex h-12 shrink-0 items-center gap-2 border-b border-line pr-2 pl-3.5">
            <span className="font-serif text-[18px] font-medium text-ink">Panneau</span>
            <button type="button" className={`${SBTN_ICON} ml-auto`} aria-label="Fermer le panneau" onClick={onClose}>
              <Icon name="x" size={16} />
            </button>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">{sections}</div>
        </aside>
      </div>
    )
  }
  return (
    <aside aria-label="Panneau de session" className="w-80 shrink-0 overflow-y-auto border-l border-line">
      {sections}
    </aside>
  )
}
