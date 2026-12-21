import { Link } from '@tanstack/react-router'
import { Component, createContext, lazy, Suspense, useContext, useMemo, useState, type ReactNode } from 'react'
import { useProjects } from '../../api/queries'
import { ProjectOverrideContext } from '../../components/ProjectSelector'
import { Icon } from '../../components/ui/Icon'
import { projectOfPath, UNITY_TOOL_LABELS, UNITY_TOOL_TABS, type UnityRef } from './unityRefs'

/** The Unity page's tools, in their own chunk: nothing loads until a card is opened. */
const UnityToolView = lazy(() => import('../unity/UnityToolView'))

/** Set by a session page: its working directory, so a Unity card reads the session's project. */
export const SessionCwdContext = createContext<string | null>(null)

const BTN = 'shrink-0 rounded-sm border border-line px-1.5 py-0.5 text-xs text-ink-muted hover:text-ink pointer-coarse:min-h-11'

/** A tool that throws stays inside its card: the message around it keeps rendering. */
class CardBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  override state = { failed: false }
  static getDerivedStateFromError() {
    return { failed: true }
  }
  override render() {
    return this.state.failed ? <p role="alert" className="text-xs text-ink-muted">Cet outil Unity n'a pas pu s'afficher.</p> : this.props.children
  }
}

/** A Unity tool under a chat message: folded until « Afficher ici », on the session's project, with a way to the Unity page. */
export function UnityChatCard({ unityRef, initiallyOpen = false }: { unityRef: UnityRef; initiallyOpen?: boolean }) {
  const cwd = useContext(SessionCwdContext)
  const projects = useProjects().data
  const project = useMemo(() => projectOfPath(projects ?? [], cwd), [projects, cwd])
  const [open, setOpen] = useState(initiallyOpen)
  const { tool, path, script } = unityRef
  const label = UNITY_TOOL_LABELS[tool]
  const name = path?.split('/').pop() ?? script ?? 'projet'
  const search = { tab: UNITY_TOOL_TABS[tool], ...(path ? { path } : {}), ...(script ? { script } : {}) }
  return (
    <section aria-label={`Unity ${label} ${name}`} className="my-1 overflow-hidden rounded-card border border-line bg-card">
      <div className="flex items-center gap-1 px-2 py-1">
        <Icon name="unity" size={14} />
        <span className="shrink-0 rounded-full bg-accent-soft px-1.5 text-[11px] text-accent">{label}</span>
        <span className="min-w-0 flex-1 truncate font-mono text-xs text-ink-muted" title={path ?? script ?? label}>{name}</span>
        <button type="button" className={BTN} aria-expanded={open} onClick={() => setOpen((value) => !value)}>
          {open ? 'Replier' : 'Afficher ici'}
        </button>
        <Link to="/unity" search={search} className={BTN} title="Ouvrir dans la page Unity">
          Unity ↗
        </Link>
      </div>
      {open ? (
        <div className="@container max-h-[40rem] overflow-auto border-t border-line p-2 text-sm">
          <ProjectOverrideContext.Provider value={project}>
            <CardBoundary>
              <Suspense fallback={<p className="text-xs text-ink-faint">Chargement…</p>}>
                <UnityToolView unityRef={unityRef} />
              </Suspense>
            </CardBoundary>
          </ProjectOverrideContext.Provider>
        </div>
      ) : null}
    </section>
  )
}
