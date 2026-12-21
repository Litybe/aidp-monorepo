import {
  buildFileTree,
  collectFolderPaths,
  collectSubtreeFolderPaths,
  flattenTree,
  highlightMatch,
  joinProjectPath,
  loadOpenFolders,
  saveOpenFolders,
  type TreeFolderNode,
} from './fileTreeUtils'

describe('fileTree', () => {
  it('builds a sorted tree with folders first and case-insensitive alpha order', () => {
    const items = [
      { path: 'Assets/zeta.prefab' },
      { path: 'Assets/Alpha.prefab' },
      { path: 'Assets/Enemies/Slime.prefab' },
      { path: 'Assets/audio/hit.wav' },
    ]
    const tree = buildFileTree(items)
    expect(tree).toHaveLength(1)
    const assets = tree[0] as TreeFolderNode<{ path: string }>
    expect(assets.kind).toBe('folder')
    expect(assets.label).toBe('Assets')
    expect(assets.fileCount).toBe(4)
    expect(assets.children.map((c) => `${c.kind}:${c.label}`)).toEqual([
      'folder:audio',
      'folder:Enemies',
      'file:Alpha.prefab',
      'file:zeta.prefab',
    ])
  })

  it('compacts single-child folder chains without repeating parent prefix', () => {
    const items = [
      { path: 'Assets/_Project/Prefabs/Enemies/Bosses/Golem.prefab' },
      { path: 'Assets/_Project/Prefabs/Enemies/Slime.prefab' },
      { path: 'Assets/_Project/Prefabs/FX/Spark.prefab' },
      { path: 'Assets/Scenes/Main.unity' },
    ]
    const tree = buildFileTree(items)
    expect(tree).toHaveLength(1)
    const assets = tree[0] as TreeFolderNode<{ path: string }>
    expect(assets.label).toBe('Assets')
    expect(assets.path).toBe('Assets')
    const prefabs = assets.children[0] as TreeFolderNode<{ path: string }>
    expect(prefabs.label).toBe('_Project/Prefabs')
    expect(prefabs.path).toBe('Assets/_Project/Prefabs')
    expect(prefabs.parentPath).toBe('Assets')
    expect(prefabs.depth).toBe(1)
    expect(prefabs.fileCount).toBe(3)
    const enemies = prefabs.children[0] as TreeFolderNode<{ path: string }>
    expect(enemies.label).toBe('Enemies')
    const bosses = enemies.children[0] as TreeFolderNode<{ path: string }>
    expect(bosses.label).toBe('Bosses')
    expect(bosses.path).toBe('Assets/_Project/Prefabs/Enemies/Bosses')
  })

  it('computes folder byte sums recursively including compacted chains', () => {
    const items = [
      { path: 'Assets/_Project/Art/Hero.png', size: 100 },
      { path: 'Assets/_Project/Art/Slime.png', size: 250 },
      { path: 'Assets/_Project/Audio/Hit.wav', size: 50 },
    ]
    const tree = buildFileTree(items, (i) => i.size)
    const root = tree[0] as TreeFolderNode<(typeof items)[number]>
    expect(root.label).toBe('Assets/_Project')
    expect(root.bytes).toBe(400)
    const art = root.children[0] as TreeFolderNode<(typeof items)[number]>
    expect(art.bytes).toBe(350)
    const audio = root.children[1] as TreeFolderNode<(typeof items)[number]>
    expect(audio.bytes).toBe(50)
  })

  it('flattens collapsed by default and force-opens without mutating saved open set', () => {
    const tree = buildFileTree([
      { path: 'Assets/A/one.prefab' },
      { path: 'Assets/B/two.prefab' },
    ])
    const saved = new Set<string>()
    expect(flattenTree(tree, saved, false)).toHaveLength(1)
    const searched = flattenTree(tree, saved, true)
    expect(searched.map((r) => r.node.label)).toEqual(['Assets', 'A', 'one.prefab', 'B', 'two.prefab'])
    expect(saved.size).toBe(0)
    expect(collectFolderPaths(tree)).toEqual(['Assets', 'Assets/A', 'Assets/B'])
    const root = tree[0] as TreeFolderNode<{ path: string }>
    expect(collectSubtreeFolderPaths(root)).toEqual(['Assets', 'Assets/A', 'Assets/B'])
  })

  it('highlights matches case-insensitively and joins project paths cleanly', () => {
    expect(highlightMatch('SlimeBoss.prefab', 'boss')).toEqual([
      { text: 'Slime', match: false },
      { text: 'Boss', match: true },
      { text: '.prefab', match: false },
    ])
    expect(joinProjectPath('D:/Game/', '/Assets/Slime.prefab')).toBe('D:/Game/Assets/Slime.prefab')
  })

  it('persists open folders per tab in localStorage', () => {
    window.localStorage.clear()
    const open = new Set(['Assets', 'Assets/Enemies'])
    saveOpenFolders('prefabs', open)
    expect(window.localStorage.getItem('aidp.unity.tree.prefabs')).not.toBeNull()
    expect([...loadOpenFolders('prefabs')]).toEqual(['Assets', 'Assets/Enemies'])
    expect(loadOpenFolders('anim').size).toBe(0)
  })
})
