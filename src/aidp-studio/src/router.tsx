import { useQueryClient, type QueryClient } from '@tanstack/react-query'
import {
  createRootRoute,
  createRoute,
  createRouter,
  lazyRouteComponent,
  Link,
  Outlet,
  useNavigate,
  useRouter,
  useRouterState,
} from '@tanstack/react-router'
import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from 'react'
import { markUnauthorized, useLoginRequired } from './api/auth'
import { IS_ANDROID, IS_DESK } from './api/base'
import { syncUiPrefs } from './api/uiPrefs'
import { LoginPage } from './components/LoginPage'
import { pageTitle } from './components/nav'
import { Sidebar } from './components/Sidebar'
import { setWindowTitle } from './desk/native'
import { ProviderUsageBar } from './components/ProviderUsageBar'
import { MobileNav } from './components/MobileNav'
import { Toaster } from './components/Toaster'
import { DeskFrame } from './components/DeskTitleBar'
import { TopBar } from './components/TopBar'
import { UpdateBanner } from './components/UpdateBanner'
import { Button } from './components/ui/Button'
import { BUTTON } from './components/ui/classes'
import { EmptyState } from './components/ui/EmptyState'
import { UnreachablePage } from './components/UnreachablePage'
import { MOBILE_QUERY, useIsMobile } from './lib/media'
import { animate, conversationSlide, hideSplash, reducedMotion } from './lib/motion'
import { ContextMenu } from './components/ContextMenu'
import { useGlobalShortcuts } from './lib/shortcuts'
import { redoLast, undoLast } from './lib/undo'
import { atelierSearch } from './pages/atelier/search'
import { PAGE_LOADERS, prefetchMainPagesWhenIdle } from './pages/loaders'
import { useConnection, useRealtime } from './realtime/context'
import type { ConnectionState } from './realtime/events'

const CommandPalette = lazy(() => import('./components/palette/CommandPalette'))
const GlobalRunDialog = lazy(() => import('./components/run/GlobalRunDialog'))

const selectUnreachable = (state: ConnectionState) => state.phase === 'unreachable'

function readHasCachedData(queryClient: QueryClient): boolean {
  return queryClient
    .getQueryCache()
    .getAll()
    .some((query) => query.state.data !== undefined && query.queryKey[0] !== 'gateway')
}

function useHasCachedData(queryClient: QueryClient, active: boolean): boolean {
  return useSyncExternalStore(
    (onStoreChange) => (active ? queryClient.getQueryCache().subscribe(onStoreChange) : () => {}),
    () => (active ? readHasCachedData(queryClient) : false),
  )
}

function Layout() {
  const unreachable = useConnection(selectUnreachable)
  const queryClient = useQueryClient()
  const { stream } = useRealtime()
  const loginRequired = useLoginRequired()
  const hasCachedData = useHasCachedData(queryClient, unreachable)
  const mobile = useIsMobile()
  const navigate = useNavigate()
  const router = useRouter()
  const pathname = useRouterState({ select: (state) => state.location.pathname })
  const [palette, setPalette] = useState(false)
  const [runDialog, setRunDialog] = useState(false)
  const fullScreen = mobile && /^\/sessions\/[^/]+/.test(pathname)
  const edgeToEdge = pathname === '/' || pathname === '/board' || pathname === '/diff' || pathname === '/search'
  const main = useRef<HTMLElement>(null)
  const shownPath = useRef(pathname)
  useLayoutEffect(() => {
    const slides = mobile && conversationSlide(shownPath.current, pathname) !== null
    if (main.current && shownPath.current !== pathname && !slides) animate(main.current, [{ opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'none' }], 180)
    shownPath.current = pathname
  }, [pathname, mobile])
  useEffect(hideSplash, [])
  useEffect(prefetchMainPagesWhenIdle, [])
  // Here, not in the Sidebar: the phone layout has none, yet its model picker reads the favourites.
  useEffect(() => {
    if (!loginRequired) void syncUiPrefs()
  }, [loginRequired])
  useGlobalShortcuts({
    openPalette: () => setPalette(true),
    go: (to) => void navigate({ to }),
    back: () => router.history.back(),
    forward: () => router.history.forward(),
    undo: () => void undoLast(),
    redo: () => void redoLast(),
  })
  useEffect(() => {
    const title = pageTitle(pathname)
    document.title = title === 'aidp-studio' ? 'aidp-studio' : `${title} · aidp-studio`
    if (IS_DESK) setWindowTitle(`${title} · AIDP Desk`)
  }, [pathname])
  if (loginRequired) return <LoginPage />
  return (
    <DeskFrame>
    <div className="flex h-dvh flex-col bg-canvas pt-[env(safe-area-inset-top)] text-sm text-ink md:flex-row">
      {mobile ? null : <Sidebar onSearch={() => setPalette(true)} />}
      <div className="flex min-h-0 min-w-0 flex-1 flex-col">
        {fullScreen ? null : <UpdateBanner />}
        {fullScreen ? null : <TopBar />}
        {unreachable && hasCachedData ? (
          <div role="status" className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-line bg-raised px-3 py-1.5 text-xs text-ink-muted">
            <span>Connexion au daemon perdue — reconnexion en cours…</span>
            <div className="flex items-center gap-2">
              {IS_ANDROID ? (
                <Button variant="secondary" size="xs" className="min-h-8 md:min-h-0" onClick={markUnauthorized}>
                  Changer l&apos;adresse
                </Button>
              ) : null}
              <Button variant="secondary" size="xs" className="min-h-8 md:min-h-0" onClick={() => stream.retryNow()}>
                Réessayer
              </Button>
            </div>
          </div>
        ) : null}
        <main ref={main} className={`min-h-0 min-w-0 flex-1 [overflow-wrap:anywhere] ${fullScreen ? 'flex flex-col overflow-hidden p-2' : edgeToEdge ? 'flex flex-col overflow-auto p-3 md:p-0' : 'overflow-auto p-3 md:p-6'}`}>
          {unreachable && !hasCachedData ? <UnreachablePage /> : <Outlet />}
        </main>
        {mobile ? null : <ProviderUsageBar />}
      </div>
      <Toaster />
      <ContextMenu />
      {mobile && !fullScreen ? <MobileNav /> : null}
      {palette ? (
        <Suspense fallback={null}>
          <CommandPalette onClose={() => setPalette(false)} onNewRun={() => setRunDialog(true)} />
        </Suspense>
      ) : null}
      {runDialog ? (
        <Suspense fallback={null}>
          <GlobalRunDialog onClose={() => setRunDialog(false)} />
        </Suspense>
      ) : null}
    </div>
    </DeskFrame>
  )
}

function NotFound() {
  return (
    <div className="mx-auto mt-16 max-w-md">
      <EmptyState icon="alert" title="Page inconnue" hint="Cette adresse ne correspond à aucune page du studio.">
        <Link to="/" className={`${BUTTON} mt-2`}>
          Retour à l'accueil
        </Link>
      </EmptyState>
    </div>
  )
}

const rootRoute = createRootRoute({ component: Layout, notFoundComponent: NotFound })

/** One chunk per page: the first load only fetches the shell and the page shown. */
const pages = [
  createRoute({ getParentRoute: () => rootRoute, path: '/', component: lazyRouteComponent(PAGE_LOADERS['/']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/board', component: lazyRouteComponent(PAGE_LOADERS['/board']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/diff', component: lazyRouteComponent(PAGE_LOADERS['/diff']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/issue/$key', component: lazyRouteComponent(PAGE_LOADERS['/issue/$key']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/inbox', component: lazyRouteComponent(PAGE_LOADERS['/inbox']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/agents', component: lazyRouteComponent(PAGE_LOADERS['/agents']) }),
  ...(IS_DESK ? [createRoute({ getParentRoute: () => rootRoute, path: '/terminals', component: lazyRouteComponent(PAGE_LOADERS['/terminals']) })] : []),
  ...(IS_DESK ? [createRoute({ getParentRoute: () => rootRoute, path: '/dev', component: lazyRouteComponent(PAGE_LOADERS['/dev']) })] : []),
  createRoute({ getParentRoute: () => rootRoute, path: '/sessions', component: lazyRouteComponent(PAGE_LOADERS['/sessions']) }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: '/sessions/new',
    validateSearch: (search: Record<string, unknown>): { project?: string } => (typeof search['project'] === 'string' ? { project: search['project'] } : {}),
    component: lazyRouteComponent(PAGE_LOADERS['/sessions/new']),
  }),
  createRoute({ getParentRoute: () => rootRoute, path: '/sessions/$id', component: lazyRouteComponent(PAGE_LOADERS['/sessions/$id']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/search', component: lazyRouteComponent(PAGE_LOADERS['/search']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/unity', component: lazyRouteComponent(PAGE_LOADERS['/unity']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/budget', component: lazyRouteComponent(PAGE_LOADERS['/budget']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/memory', component: lazyRouteComponent(PAGE_LOADERS['/memory']) }),
  createRoute({ getParentRoute: () => rootRoute, path: '/art', component: lazyRouteComponent(PAGE_LOADERS['/art']) }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: '/atelier',
    validateSearch: atelierSearch,
    component: lazyRouteComponent(PAGE_LOADERS['/atelier']),
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: '/settings',
    component: lazyRouteComponent(PAGE_LOADERS['/settings']),
  }),
] as const

const routeTree = rootRoute.addChildren([...pages])

export function createAppRouter() {
  return createRouter({
    routeTree,
    defaultPreload: false,
    // Keyframes of `push` and `pop`: index.css. A browser without view transitions just shows the page.
    // One that knows them without their types would run an empty one on every navigation.
    defaultViewTransition: globalThis.CSS?.supports?.('selector(:active-view-transition-type(push))')
      ? {
          types: ({ fromLocation, toLocation }) => {
            const slide = window.matchMedia(MOBILE_QUERY).matches && !reducedMotion() ? conversationSlide(fromLocation?.pathname, toLocation.pathname) : null
            return slide ? [slide] : false
          },
        }
      : false,
  })
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
