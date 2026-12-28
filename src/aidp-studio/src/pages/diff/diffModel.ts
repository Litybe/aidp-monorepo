import type { DiffAlert } from '../../api/generated/DiffAlert'
import type { DiffFile } from '../../api/generated/DiffFile'
import type { DiffLine } from '../../api/generated/DiffLine'
import type { ReviewThread } from '../../api/generated/ReviewThread'

export interface DiffTarget {
  repo?: string | undefined
  number?: number | undefined
  sessionId?: string | undefined
  key?: string | undefined
  file?: string | undefined
}

export interface FileGroup {
  dir: string
  files: DiffFile[]
}

export interface SplitRow {
  left: DiffLine | null
  right: DiffLine | null
}

export interface InlineCommentTarget {
  line: number
  side: 'RIGHT' | 'LEFT'
}

export function parseDiffSearch(raw: Record<string, unknown>): DiffTarget {
  const str = (key: string): string | undefined => (typeof raw[key] === 'string' && raw[key].trim() !== '' ? raw[key] : undefined)
  const numRaw = raw['number']
  const num = typeof numRaw === 'number' && Number.isFinite(numRaw) ? numRaw : typeof numRaw === 'string' && /^\d+$/.test(numRaw) ? Number(numRaw) : undefined
  return {
    repo: str('repo'),
    number: num,
    sessionId: str('sessionId'),
    key: str('key'),
    file: str('file'),
  }
}

/** Extracts `owner/name` from a GitHub PR URL such as `https://github.com/org/repo/pull/91`. */
export function prRepoFromUrl(url: string | null | undefined): string | null {
  if (!url) return null
  const match = /^https?:\/\/[^/]+\/([^/]+\/[^/]+)\/pull\/\d+/.exec(url)
  return match?.[1] ?? null
}

export function groupFilesByDir(files: readonly DiffFile[]): FileGroup[] {
  const map = new Map<string, DiffFile[]>()
  for (const file of files) {
    const slash = file.path.lastIndexOf('/')
    const dir = slash > 0 ? file.path.slice(0, slash) : '.'
    const list = map.get(dir)
    if (list) list.push(file)
    else map.set(dir, [file])
  }
  return [...map.entries()].map(([dir, group]) => ({ dir, files: group }))
}

export type DiffScope = 'uncommitted' | 'branch' | 'last'

export interface FileTreeNode {
  name: string
  path: string
  file?: DiffFile
  children: FileTreeNode[]
}

/** Hierarchical folders/files of a diff; folders first, then alphabetical. */
export function buildFileTree(files: readonly DiffFile[]): FileTreeNode[] {
  const root: FileTreeNode = { name: '', path: '', children: [] }
  for (const file of files) {
    let node = root
    const parts = file.path.split('/')
    parts.forEach((name, index) => {
      const path = parts.slice(0, index + 1).join('/')
      let child = node.children.find((c) => c.name === name && Boolean(c.file) === (index === parts.length - 1))
      if (!child) {
        child = { name, path, children: [] }
        if (index === parts.length - 1) child.file = file
        node.children.push(child)
      }
      node = child
    })
  }
  const sort = (nodes: FileTreeNode[]) => {
    nodes.sort((a, b) => Number(Boolean(a.file)) - Number(Boolean(b.file)) || a.name.localeCompare(b.name))
    nodes.forEach((n) => sort(n.children))
  }
  sort(root.children)
  return root.children
}

export function baseName(path: string): string {
  const slash = path.lastIndexOf('/')
  return slash >= 0 ? path.slice(slash + 1) : path
}

export function commentTargetOfLine(line: DiffLine): InlineCommentTarget | null {
  if (line.kind === 'del' && line.oldLine !== null) return { line: line.oldLine, side: 'LEFT' }
  if ((line.kind === 'add' || line.kind === 'context') && line.newLine !== null) return { line: line.newLine, side: 'RIGHT' }
  return null
}

/** A thread's line number counts in the old file when its hunk ends on a deletion, in the new file otherwise. */
export function isThreadOnLine(thread: ReviewThread, line: DiffLine): boolean {
  if (thread.line === null) return false
  const onDeletion = thread.comments[0]?.diff_hunk?.split('\n').findLast((row) => row !== '' && !row.startsWith('\\'))?.startsWith('-') ?? false
  return onDeletion ? line.kind === 'del' && line.oldLine === thread.line : line.newLine === thread.line
}

/** Pairs consecutive deletions and additions into side-by-side rows for split view. */
export function toSplitRows(lines: readonly DiffLine[]): SplitRow[] {
  const rows: SplitRow[] = []
  let dels: DiffLine[] = []
  let adds: DiffLine[] = []
  const flush = () => {
    const len = Math.max(dels.length, adds.length)
    for (let i = 0; i < len; i++) {
      rows.push({ left: dels[i] ?? null, right: adds[i] ?? null })
    }
    dels = []
    adds = []
  }
  for (const line of lines) {
    if (line.kind === 'del') {
      dels.push(line)
    } else if (line.kind === 'add') {
      adds.push(line)
    } else {
      flush()
      rows.push({ left: line, right: line })
    }
  }
  flush()
  return rows
}

export const ALERT_LABELS: Record<DiffAlert['kind'], string> = {
  missingMeta: 'fichier .meta absent du diff',
  orphanMeta: '.meta sans son asset dans le diff',
  conflictMarker: 'marqueurs de conflit <<<<<<< / >>>>>>> ajoutés',
  duplicateGuid: 'GUID dupliqué avec un autre .meta ajouté',
}

/** Groups alert kinds by file path. */
export function alertsByPath(alerts: DiffAlert[] | undefined): Map<string, DiffAlert['kind'][]> {
  const byPath = new Map<string, DiffAlert['kind'][]>()
  for (const alert of alerts ?? []) byPath.set(alert.path, [...(byPath.get(alert.path) ?? []), alert.kind])
  return byPath
}
