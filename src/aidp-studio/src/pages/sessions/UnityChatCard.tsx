import { Button } from '../../components/ui/Button'
import { Link } from '@tanstack/react-router'
import { Component, createContext, useContext, useEffect, useMemo, useState, type ComponentType, type ReactNode } from 'react'
import { useProjects } from '../../api/queries'
import { ProjectOverrideContext, selectProject } from '../../components/ProjectSelector'
import { CARD_ACTION, CARD_BODY, ChatCard, folderOf } from './ChatCard'
import { projectOfPath, UNITY_TOOL_LABELS, UNITY_TOOL_TABS, type UnityRef } from './unityRefs'

let loadedToolView: ComponentType<{ unityRef: UnityRef }> | null = null

/**
 * The Unity page's tools, in their own chunk: nothing loads until a card is opened.
 * Not `lazy`: React holds the reveal of a Suspense fallback back by 300 ms, on every card.
 */
function ToolView({ unityRef }: { unityRef: UnityRef }) {
  const [View, setView] = useState(() => loadedToolView)
  const [failure, setFailure] = useState<unknown>(null)
  useEffect(() => {
    if (View) return
    let live = true
    import('../unity/UnityToolView').then(
      (module) => {
        loadedToolView = module.default
        if (live) setView(() => module.default)
      },
      (error: unknown) => {
        if (live) setFailure(error)
      },
    )
    return () => {
      live = false
    }
  }, [View])
  if (failure) throw failure
  return View ? <View unityRef={unityRef} /> : <p className="text-xs text-ink-faint">Chargement…</p>
}

/** Set by a session page: its working directory, so a Unity card reads the session's project. */
export const SessionCwdContext = createContext<string | null>(null)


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
  const folder = path ? folderOf(path) : ''
  return (
    <ChatCard
      family="unity"
      icon="unity"
      label={`Unity ${label} ${name}`}
      title={name}
      hint={path ?? script ?? label}
      meta={folder ? `${label} Unity · ${folder}` : `${label} Unity`}
      actions={
        <>
          <Button variant={open ? 'secondary' : 'soft'} size="sm" aria-expanded={open} onClick={() => setOpen((value) => !value)}>
            {open ? 'Replier' : 'Afficher ici'}
          </Button>
          <Link to="/unity" search={search} className={CARD_ACTION} title="Ouvrir dans la page Unity" onClick={() => project && selectProject(project)}>
            Unity ↗
          </Link>
        </>
      }
    >
      {open ? (
        <div className={`${CARD_BODY} @container max-h-[40rem] overflow-auto p-2 text-sm`}>
          <ProjectOverrideContext.Provider value={project}>
            <CardBoundary>
              <ToolView unityRef={unityRef} />
            </CardBoundary>
          </ProjectOverrideContext.Provider>
        </div>
      ) : null}
    </ChatCard>
  )
}
