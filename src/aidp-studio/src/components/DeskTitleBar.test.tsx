import { QueryClientProvider } from '@tanstack/react-query'
import { act, createEvent, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { createMemoryHistory, createRootRoute, createRoute, createRouter, Outlet, RouterProvider } from '@tanstack/react-router'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { requestOpenTab } from '../desk/tabs'
import { mockApi, testQueryClient } from '../test/harness'
import { DeskTitleBar } from './DeskTitleBar'

type Handler = (event: { payload: { path: string; title: string } }) => void

let attach: Handler | undefined
let hover: ((event: { payload: { active: boolean; title: string } }) => void) | undefined
const invoke = vi.fn()
const win = { setTitle: vi.fn(), minimize: vi.fn(), toggleMaximize: vi.fn(), close: vi.fn(), isMaximized: vi.fn().mockResolvedValue(false), onResized: vi.fn().mockResolvedValue(() => undefined) }

beforeEach(() => {
  vi.stubEnv('MODE', 'desk')
  attach = undefined
  hover = undefined
  win.close.mockClear()
  invoke.mockReset().mockImplementation((cmd: string) => Promise.resolve(cmd === 'list_desk_windows' ? [{ label: 'detached-1', title: 'Board · AIDP Desk' }] : cmd === 'drop_tab_at_cursor' ? '' : undefined))
  ;(window as unknown as { __TAURI__: unknown }).__TAURI__ = {
    core: { invoke },
    event: { listen: (name: string, handler: Handler) => ((name === 'aidp://tab-drag-hover' ? (hover = handler as unknown as typeof hover) : (attach = handler)), Promise.resolve(() => undefined)) },
    window: { getCurrentWindow: () => win },
  }
  mockApi({ 'GET /sessions/unified?origin=studio-chat,run,flow,pr-fix&limit=60': { body: [{ session: { id: 's1', status: 'running', title: 'Alpha', startedAt: '2026-11-06T10:00:00Z' } }] } })
})

afterEach(() => {
  delete (window as unknown as { __TAURI__?: unknown }).__TAURI__
  vi.unstubAllEnvs()
})

/** The title bar sits in the layout, above every page, as in the app. */
function show() {
  const root = createRootRoute({ component: () => (<><DeskTitleBar /><Outlet /></>) })
  const page = (path: string) => createRoute({ getParentRoute: () => root, path, component: () => <p>{path}</p> })
  const router = createRouter({ routeTree: root.addChildren(['/', '/board', '/sessions/$id'].map(page)), history: createMemoryHistory({ initialEntries: ['/'] }) })
  return render(<QueryClientProvider client={testQueryClient()}><RouterProvider router={router} /></QueryClientProvider>)
}
const tabs = () => screen.getAllByRole('tab')

describe('DeskTitleBar', () => {
  it('keeps the tab bar and its empty zone draggable for the native window', async () => {
    show()
    expect(await screen.findByRole('tablist')).toHaveAttribute('data-tauri-drag-region')
    expect(screen.getByTestId('tabs-drag-zone')).toHaveAttribute('data-tauri-drag-region')
    expect(screen.getByRole('toolbar')).toHaveAttribute('data-tauri-drag-region')
  })

  it('drives the native window', async () => {
    show()
    fireEvent.click(await screen.findByRole('button', { name: 'Réduire' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Agrandir' }))
    fireEvent.click(screen.getByRole('button', { name: 'Fermer' }))
    expect([win.minimize, win.toggleMaximize, win.close].map((fn) => fn.mock.calls.length)).toEqual([1, 1, 1])
  })

  it('opens, switches and closes tabs; the last one is replaced by a home tab', async () => {
    show()
    expect(await screen.findAllByRole('tab')).toHaveLength(1)
    fireEvent.click(screen.getByRole('button', { name: 'Nouvel onglet' }))
    await waitFor(() => expect(tabs()).toHaveLength(2))
    expect(tabs()[1]).toHaveAttribute('aria-selected', 'true')
    fireEvent.click(tabs()[0]!)
    expect(tabs()[0]).toHaveAttribute('aria-selected', 'true')
    fireEvent(tabs()[1]!, new MouseEvent('auxclick', { button: 1, bubbles: true }))
    expect(tabs()).toHaveLength(1)
    fireEvent.click(within(tabs()[0]!).getByRole('button', { name: /Fermer l'onglet/ }))
    expect(tabs()).toHaveLength(1)
    expect(win.close).not.toHaveBeenCalled()
  })

  it('opens a route requested elsewhere (Ctrl+click in the sidebar) in a new tab', async () => {
    show()
    await screen.findAllByRole('tab')
    act(() => requestOpenTab('/board'))
    await waitFor(() => expect(tabs()).toHaveLength(2))
    expect(tabs()[1]).toHaveTextContent('Board')
    act(() => requestOpenTab('//evil.com'))
    expect(tabs()).toHaveLength(2)
  })

  it('receives a tab moved from another window', async () => {
    show()
    await waitFor(() => expect(attach).toBeDefined())
    act(() => attach?.({ payload: { path: '/sessions/s1', title: 'Alpha' } }))
    await waitFor(() => expect(tabs()).toHaveLength(2))
    expect(tabs()[1]).toHaveTextContent('Alpha')
    act(() => attach?.({ payload: { path: 'http://evil.com', title: 'x' } }))
    expect(tabs()).toHaveLength(2)
  })

  it('detaches a tab through the context menu, and moves one to another window', async () => {
    show()
    await screen.findAllByRole('tab')
    fireEvent.click(screen.getByRole('button', { name: 'Nouvel onglet' }))
    await waitFor(() => expect(tabs()).toHaveLength(2))
    fireEvent.contextMenu(tabs()[0]!)
    expect(await screen.findByRole('menuitem', { name: 'Détacher dans une fenêtre' })).toBeEnabled()
    expect(await screen.findByRole('menuitem', { name: 'Déplacer vers Board · AIDP Desk' })).toBeInTheDocument()
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Détacher dans une fenêtre' }))
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('open_window', { route: '/' }))
    await waitFor(() => expect(tabs()).toHaveLength(1))
    // the only tab left cannot be detached, nor can its siblings be closed
    fireEvent.contextMenu(tabs()[0]!)
    expect(await screen.findByRole('menuitem', { name: 'Détacher dans une fenêtre' })).toHaveAttribute('aria-disabled', 'true')
    expect(screen.getByRole('menuitem', { name: 'Fermer les autres' })).toHaveAttribute('aria-disabled', 'true')
    // moving the only tab closes this window
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Déplacer vers Board · AIDP Desk' }))
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('transfer_tab', { targetLabel: 'detached-1', path: '/', title: 'Accueil' }))
    await waitFor(() => expect(win.close).toHaveBeenCalled())
  })

  it('drops a tab dragged out of the bar at the cursor, and reorders inside it', async () => {
    show()
    await screen.findAllByRole('tab')
    fireEvent.click(screen.getByRole('button', { name: 'Nouvel onglet' }))
    await waitFor(() => expect(tabs()).toHaveLength(2))
    const data = { setData: vi.fn(), effectAllowed: '', dropEffect: 'none' }
    fireEvent.dragStart(tabs()[1]!, { dataTransfer: data })
    fireEvent.drop(tabs()[0]!, { dataTransfer: data })
    expect(tabs()).toHaveLength(2)
    fireEvent.dragStart(tabs()[0]!, { dataTransfer: data })
    const end = createEvent.dragEnd(tabs()[0]!, { dataTransfer: data })
    Object.defineProperties(end, { clientX: { value: 300 }, clientY: { value: 400 } }) // jsdom's drag events carry no pointer position
    fireEvent(tabs()[0]!, end)
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('drop_tab_at_cursor', expect.objectContaining({ path: expect.any(String) })))
    await waitFor(() => expect(tabs()).toHaveLength(1))
  })

  it('shows a ghost tab while another window drags a tab over this one, until it lands or leaves', async () => {
    show()
    await waitFor(() => expect(hover).toBeDefined())
    act(() => hover?.({ payload: { active: true, title: 'Alpha' } }))
    expect(screen.getByTestId('ghost-tab')).toHaveTextContent('Alpha')
    expect(tabs()).toHaveLength(1)
    act(() => hover?.({ payload: { active: false, title: 'Alpha' } }))
    expect(screen.queryByTestId('ghost-tab')).toBeNull()
    act(() => hover?.({ payload: { active: true, title: 'Alpha' } }))
    act(() => attach?.({ payload: { path: '/sessions/s1', title: 'Alpha' } }))
    await waitFor(() => expect(tabs()).toHaveLength(2))
    expect(screen.queryByTestId('ghost-tab')).toBeNull()
  })

  it('marks the insertion point while reordering, and asks the shell when the pointer is lost', async () => {
    show()
    await screen.findAllByRole('tab')
    fireEvent.click(screen.getByRole('button', { name: 'Nouvel onglet' }))
    await waitFor(() => expect(tabs()).toHaveLength(2))
    const data = { setData: vi.fn(), effectAllowed: '', dropEffect: 'none' }
    fireEvent.dragStart(tabs()[0]!, { dataTransfer: data })
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('tab_drag_start', { title: 'Accueil' }))
    fireEvent.dragOver(tabs()[1]!, { dataTransfer: data, clientX: 0 }) // jsdom boxes are empty: left half of the second tab
    expect(screen.getByTestId('drop-slot')).toBeInTheDocument()
    const end = createEvent.dragEnd(tabs()[0]!, { dataTransfer: data })
    Object.defineProperties(end, { clientX: { value: 0 }, clientY: { value: 0 } }) // none at 0,0: outside the window
    fireEvent(tabs()[0]!, end)
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('tab_drag_end'))
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('drop_tab_at_cursor', expect.objectContaining({ trusted: false, solo: false })))
    expect(screen.queryByTestId('drop-slot')).toBeNull()
  })
})
