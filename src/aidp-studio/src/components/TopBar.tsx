import { useRouterState } from '@tanstack/react-router'
import { apiPost, routes, useApiAction } from '../api/actions'
import { useDispatcherPaused, useProjects } from '../api/queries'
import { useIsMobile } from '../lib/media'
import { DaemonIndicator } from './DaemonIndicator'
import { DispatcherIndicator } from './DispatcherIndicator'
import { pageTitle } from './nav'
import { ProjectSelector, useCurrentProject } from './ProjectSelector'
import { NewRunButton } from './run/LaunchButtons'
import { BUTTON, BUTTON_PRIMARY } from './ui/classes'
import { Icon } from './ui/Icon'

/**
 * Always visible. Desktop: Newsreader page title, mono project context, dispatcher state and primary page action.
 * Phone: project, daemon, compact « Nouveau run » (« Nouveau run » lives in the Board's ⋯ menu there).
 */
export function TopBar() {
  const mobile = useIsMobile()
  const pathname = useRouterState({ select: (state) => state.location.pathname })
  const projectId = useCurrentProject()
  const projects = useProjects().data
  const projectName = projects?.find((project) => project.id === projectId)?.name
  const paused = useDispatcherPaused()
  const dispatcher = useApiAction((verb: 'pause' | 'resume') => apiPost(routes.dispatcher(verb), verb === 'pause' ? { paused: true } : undefined))
  const hideNewRun = mobile && pathname === '/board'
  if (mobile) {
    return (
      <header className="flex h-12 shrink-0 items-center gap-2 border-b border-line bg-panel px-3">
        <ProjectSelector className="min-w-0 max-w-44" />
        <DaemonIndicator className="[&>span:last-child]:sr-only" />
        <div className="ml-auto flex items-center gap-2">
          {hideNewRun ? null : <NewRunButton compact />}
        </div>
      </header>
    )
  }
  return (
    <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line bg-panel px-4">
      <h2 className="shrink-0 font-serif text-[22px] leading-none font-medium tracking-[-0.005em] text-ink" aria-live="polite">
        {pageTitle(pathname)}
      </h2>
      {projectName ? <span className="truncate font-mono text-xs text-ink-faint">{projectName}</span> : null}
      <div className="ml-auto flex items-center gap-2">
        <DispatcherIndicator />
        {pathname === '/' ? (
          <button
            type="button"
            className={paused ? BUTTON_PRIMARY : BUTTON}
            disabled={dispatcher.feedback.pending}
            onClick={() => dispatcher.run(paused ? 'resume' : 'pause')}
          >
            <Icon name={paused ? 'play' : 'pause'} size={13} />
            {paused ? 'Reprendre le dispatcher' : 'Pause du dispatcher'}
          </button>
        ) : (
          <NewRunButton />
        )}
      </div>
    </header>
  )
}
