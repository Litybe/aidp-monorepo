import { fireEvent, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { mockFetch, renderPage } from '../../test/render'
import { FileTree } from './FileTree'

const ITEMS = [
  { path: 'Assets/_Project/Prefabs/Enemies/Golem.prefab', size: 120 },
  { path: 'Assets/_Project/Prefabs/Enemies/Slime.prefab', size: 80 },
  { path: 'Assets/_Project/Prefabs/FX/Spark.prefab', size: 40 },
]

beforeEach(() => {
  window.localStorage.clear()
  mockFetch({
    'GET /unity/status': {
      body: {
        editor: { running: false, pid: null, projectPath: 'D:/Game' },
        lock: { held: false, holder: null },
        lastCompile: null,
        lastPlaytest: null,
      },
    },
  })
})

afterEach(() => vi.unstubAllGlobals())

describe('FileTree', () => {
  it('starts collapsed, opens folder on click, persists in localStorage and selects file', async () => {
    const onSelect = vi.fn()
    renderPage(
      <FileTree
        items={ITEMS}
        storageKey="prefabs"
        ariaLabel="Arbre test"
        onSelect={onSelect}
        searchPlaceholder="Rechercher"
      />,
    )
    const root = screen.getByRole('treeitem', { name: /Assets\/_Project\/Prefabs/ })
    expect(root).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByRole('treeitem', { name: /Enemies/ })).not.toBeInTheDocument()

    await userEvent.click(root)
    expect(root).toHaveAttribute('aria-expanded', 'true')
    expect(JSON.parse(window.localStorage.getItem('aidp.unity.tree.prefabs') ?? '[]')).toContain('Assets/_Project/Prefabs')

    const enemies = screen.getByRole('treeitem', { name: /Enemies/ })
    await userEvent.click(enemies)
    const golem = screen.getByRole('treeitem', { name: /Golem\.prefab/ })
    await userEvent.click(golem)
    expect(onSelect).toHaveBeenCalledWith(ITEMS[0])
  })

  it('supports Windows Explorer keyboard navigation and Ctrl+F focus', async () => {
    const onSelect = vi.fn()
    renderPage(
      <FileTree
        items={ITEMS}
        storageKey="anim"
        ariaLabel="Arbre clavier"
        onSelect={onSelect}
        searchPlaceholder="Rechercher"
      />,
    )
    const root = screen.getByRole('treeitem', { name: /Assets\/_Project\/Prefabs/ })
    root.focus()
    fireEvent.keyDown(root, { key: 'ArrowRight' })
    expect(root).toHaveAttribute('aria-expanded', 'true')
    fireEvent.keyDown(root, { key: 'ArrowRight' })
    const enemies = screen.getByRole('treeitem', { name: /Enemies/ })
    expect(enemies).toHaveFocus()

    fireEvent.keyDown(enemies, { key: 'ArrowRight' })
    fireEvent.keyDown(enemies, { key: 'ArrowDown' })
    const golem = screen.getByRole('treeitem', { name: /Golem\.prefab/ })
    expect(golem).toHaveFocus()
    fireEvent.keyDown(golem, { key: 'Enter' })
    expect(onSelect).toHaveBeenCalledWith(ITEMS[0])

    fireEvent.keyDown(golem, { key: 'ArrowLeft' })
    expect(enemies).toHaveFocus()
    fireEvent.keyDown(enemies, { key: 'ArrowLeft' })
    expect(enemies).toHaveAttribute('aria-expanded', 'false')

    fireEvent.keyDown(enemies, { key: 'f', ctrlKey: true })
    expect(screen.getByRole('searchbox', { name: 'Recherche' })).toHaveFocus()
  })

  it('auto-expands matching folders during search without overwriting saved localStorage state', async () => {
    renderPage(
      <FileTree
        items={ITEMS}
        storageKey="lightlab"
        ariaLabel="Arbre recherche"
        searchPlaceholder="Rechercher"
      />,
    )
    await userEvent.type(screen.getByRole('searchbox', { name: 'Recherche' }), 'Slime')
    expect(screen.getByRole('treeitem', { name: /Slime\.prefab/ })).toBeInTheDocument()
    expect(screen.queryByRole('treeitem', { name: /Spark\.prefab/ })).not.toBeInTheDocument()
    expect(JSON.parse(window.localStorage.getItem('aidp.unity.tree.lightlab') ?? '[]')).toEqual([])
  })

  it('opens context menu and copies path via clipboard', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    renderPage(
      <FileTree
        items={ITEMS}
        storageKey="scenes"
        ariaLabel="Arbre menu"
      />,
    )
    const root = screen.getByRole('treeitem', { name: /Assets\/_Project\/Prefabs/ })
    fireEvent.contextMenu(root)
    expect(screen.getByRole('menu')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('menuitem', { name: 'Copier le chemin' }))
    expect(writeText).toHaveBeenCalledWith('Assets/_Project/Prefabs')
    expect(screen.queryByRole('menu')).not.toBeInTheDocument()
  })

  it('renders compacted table variant with folder summed bytes', () => {
    renderPage(
      <FileTree
        items={ITEMS}
        storageKey="build-assets"
        ariaLabel="Arbre build"
        getBytes={(i) => i.size}
        columns={[
          {
            key: 'size',
            label: 'Taille',
            renderFile: (i) => `${i.size} o`,
            renderFolder: (f) => `${f.bytes} o`,
          },
        ]}
      />,
    )
    expect(screen.getByText('240 o')).toBeInTheDocument()
  })
})
