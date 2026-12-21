export interface TreeItem {
  path: string
}

export interface TreeFileNode<T extends TreeItem> {
  kind: 'file'
  path: string
  name: string
  label: string
  item: T
  depth: number
  parentPath: string | null
}

export interface TreeFolderNode<T extends TreeItem> {
  kind: 'folder'
  path: string
  name: string
  label: string
  children: TreeNode<T>[]
  fileCount: number
  bytes: number
  depth: number
  parentPath: string | null
}

export type TreeNode<T extends TreeItem> = TreeFileNode<T> | TreeFolderNode<T>

export interface FlatRow<T extends TreeItem> {
  node: TreeNode<T>
  depth: number
  parentPath: string | null
  isOpen: boolean
}

interface RawFolder<T extends TreeItem> {
  name: string
  path: string
  folders: Map<string, RawFolder<T>>
  files: Array<{ name: string; path: string; item: T }>
}

const STORAGE_PREFIX = 'aidp.unity.tree.'

const cmpAlpha = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: 'base' })

export function normalizeAssetPath(raw: string): string {
  return raw.replace(/\\/g, '/').replace(/^\/+|\/+$/g, '')
}

function makeRawFolder<T extends TreeItem>(name: string, path: string): RawFolder<T> {
  return { name, path, folders: new Map(), files: [] }
}

function finalizeFolder<T extends TreeItem>(
  raw: RawFolder<T>,
  getBytes?: (item: T) => number,
): TreeFolderNode<T> {
  let current = raw
  const segments = [raw.name]
  while (current.folders.size === 1 && current.files.length === 0) {
    const only = current.folders.values().next().value
    if (!only) break
    current = only
    segments.push(current.name)
  }
  const folderNodes = [...current.folders.values()]
    .sort((a, b) => cmpAlpha(a.name, b.name))
    .map((sub) => finalizeFolder(sub, getBytes))
  const fileNodes: TreeFileNode<T>[] = [...current.files]
    .sort((a, b) => cmpAlpha(a.name, b.name))
    .map((file) => ({
      kind: 'file',
      path: file.path,
      name: file.name,
      label: file.name,
      item: file.item,
      depth: 0,
      parentPath: null,
    }))
  const children: TreeNode<T>[] = [...folderNodes, ...fileNodes]
  let fileCount = fileNodes.length
  let bytes = fileNodes.reduce((sum, file) => sum + (getBytes ? getBytes(file.item) : 0), 0)
  for (const folder of folderNodes) {
    fileCount += folder.fileCount
    bytes += folder.bytes
  }
  return {
    kind: 'folder',
    path: current.path,
    name: current.name,
    label: segments.join('/'),
    children,
    fileCount,
    bytes,
    depth: 0,
    parentPath: null,
  }
}

function assignHierarchy<T extends TreeItem>(
  nodes: TreeNode<T>[],
  depth: number,
  parentPath: string | null,
): void {
  for (const node of nodes) {
    node.depth = depth
    node.parentPath = parentPath
    if (node.kind === 'folder') assignHierarchy(node.children, depth + 1, node.path)
  }
}

export function buildFileTree<T extends TreeItem>(
  items: readonly T[],
  getBytes?: (item: T) => number,
): TreeNode<T>[] {
  const root = makeRawFolder<T>('', '')
  for (const item of items) {
    const norm = normalizeAssetPath(item.path)
    const parts = norm.split('/').filter(Boolean)
    if (parts.length === 0) continue
    let folder = root
    for (let i = 0; i < parts.length - 1; i++) {
      const part = parts[i] ?? ''
      const nextPath = folder.path ? `${folder.path}/${part}` : part
      let sub = folder.folders.get(part)
      if (!sub) {
        sub = makeRawFolder(part, nextPath)
        folder.folders.set(part, sub)
      }
      folder = sub
    }
    const fileName = parts[parts.length - 1] ?? norm
    folder.files.push({ name: fileName, path: norm, item })
  }
  const folderNodes = [...root.folders.values()]
    .sort((a, b) => cmpAlpha(a.name, b.name))
    .map((sub) => finalizeFolder(sub, getBytes))
  const fileNodes: TreeFileNode<T>[] = [...root.files]
    .sort((a, b) => cmpAlpha(a.name, b.name))
    .map((file) => ({
      kind: 'file',
      path: file.path,
      name: file.name,
      label: file.name,
      item: file.item,
      depth: 0,
      parentPath: null,
    }))
  const nodes: TreeNode<T>[] = [...folderNodes, ...fileNodes]
  assignHierarchy(nodes, 0, null)
  return nodes
}

export function collectFolderPaths<T extends TreeItem>(nodes: readonly TreeNode<T>[]): string[] {
  const out: string[] = []
  for (const node of nodes) {
    if (node.kind === 'folder') {
      out.push(node.path)
      out.push(...collectFolderPaths(node.children))
    }
  }
  return out
}

export function collectSubtreeFolderPaths<T extends TreeItem>(folder: TreeFolderNode<T>): string[] {
  return [folder.path, ...collectFolderPaths(folder.children)]
}

export function flattenTree<T extends TreeItem>(
  nodes: readonly TreeNode<T>[],
  openSet: ReadonlySet<string>,
  forceOpen = false,
): FlatRow<T>[] {
  const out: FlatRow<T>[] = []
  const walk = (list: readonly TreeNode<T>[]) => {
    for (const node of list) {
      const isOpen = node.kind === 'folder' && (forceOpen || openSet.has(node.path))
      out.push({ node, depth: node.depth, parentPath: node.parentPath, isOpen })
      if (isOpen && node.kind === 'folder') walk(node.children)
    }
  }
  walk(nodes)
  return out
}

export function loadOpenFolders(tab: string): Set<string> {
  try {
    const raw = window.localStorage.getItem(`${STORAGE_PREFIX}${tab}`)
    if (!raw) return new Set()
    const parsed: unknown = JSON.parse(raw)
    if (!Array.isArray(parsed)) return new Set()
    return new Set(parsed.filter((v): v is string => typeof v === 'string'))
  } catch {
    return new Set()
  }
}

export function saveOpenFolders(tab: string, open: ReadonlySet<string>): void {
  try {
    window.localStorage.setItem(`${STORAGE_PREFIX}${tab}`, JSON.stringify([...open]))
  } catch {
    // Ignore storage quota or private mode failures.
  }
}

export function joinProjectPath(projectPath: string, relativePath: string): string {
  const base = projectPath.replace(/[\\/]+$/, '')
  const rel = normalizeAssetPath(relativePath)
  if (!base) return rel
  if (!rel) return base
  return `${base}/${rel}`
}

export interface HighlightPart {
  text: string
  match: boolean
}

export function highlightMatch(text: string, query: string): HighlightPart[] {
  const needle = query.trim()
  if (!needle) return [{ text, match: false }]
  const lowerText = text.toLowerCase()
  const lowerNeedle = needle.toLowerCase()
  const parts: HighlightPart[] = []
  let cursor = 0
  while (cursor < text.length) {
    const idx = lowerText.indexOf(lowerNeedle, cursor)
    if (idx === -1) {
      parts.push({ text: text.slice(cursor), match: false })
      break
    }
    if (idx > cursor) parts.push({ text: text.slice(cursor, idx), match: false })
    parts.push({ text: text.slice(idx, idx + needle.length), match: true })
    cursor = idx + needle.length
  }
  return parts
}

export async function copyToClipboard(text: string): Promise<boolean> {
  const fallback = (): boolean => {
    try {
      const area = document.createElement('textarea')
      area.value = text
      area.style.position = 'fixed'
      area.style.opacity = '0'
      document.body.appendChild(area)
      area.select()
      const ok = document.execCommand('copy')
      area.remove()
      return ok
    } catch {
      return false
    }
  }
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text)
      return true
    } catch {
      return fallback()
    }
  }
  return fallback()
}
