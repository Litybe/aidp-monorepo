// Unified diff of one file, cut into lines for display. No syntax highlighting.

export type DiffLineKind = 'add' | 'del' | 'hunk' | 'ctx' | 'note'

export interface DiffLine {
  kind: DiffLineKind
  text: string
  /** Line numbers from the `@@` headers; null on a header and where a side has no such line. */
  oldLine?: number | null
  newLine?: number | null
}

/** Lines shown before the « afficher tout » button. */
export const DIFF_LINE_CAP = 400
/** A file with more changed lines than this starts folded. */
export const FOLD_ABOVE_LINES = 80
/** Changed lines shown open in total; the files after that start folded. */
export const OPEN_BUDGET_LINES = 300
/** Files listed before the « afficher les autres » button. */
export const FILE_CAP = 60

/** Number of lines `parseDiff` yields, without building them. */
export function countDiffLines(patch: string): number {
  if (patch === '') return 0
  let count = 1
  for (let at = patch.indexOf('\n'); at !== -1; at = patch.indexOf('\n', at + 1)) count++
  return patch.endsWith('\n') ? count - 1 : count
}

export function parseDiff(patch: string, limit?: number): DiffLine[] {
  // One extra piece, so a trailing '' (final newline) can be told from a real line.
  const lines = patch.replace(/\r\n/g, '\n').split('\n', limit === undefined ? undefined : limit + 1)
  if (lines.at(-1) === '') lines.pop()
  let oldAt: number | null = null
  let newAt = 0
  return lines.slice(0, limit).map((text): DiffLine => {
    if (text.startsWith('@@')) {
      const head = /^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(text)
      oldAt = head ? Number(head[1]) : null
      newAt = head ? Number(head[2]) : 0
      return { kind: 'hunk', text }
    }
    if (text.startsWith('\\') || oldAt === null) return { kind: text.startsWith('\\') ? 'note' : kindOf(text), text }
    if (text.startsWith('+')) return { kind: 'add', text, oldLine: null, newLine: newAt++ }
    if (text.startsWith('-')) return { kind: 'del', text, oldLine: oldAt++, newLine: null }
    return { kind: 'ctx', text, oldLine: oldAt++, newLine: newAt++ }
  })
}

function kindOf(text: string): DiffLineKind {
  return text.startsWith('+') ? 'add' : text.startsWith('-') ? 'del' : 'ctx'
}

/** Added and deleted lines of a patch (the `+++`/`---` file headers before the first `@@` do not count). */
export function countAddDel(patch: string): { additions: number; deletions: number } {
  let additions = 0
  let deletions = 0
  let inHunk = false
  for (const line of patch.split('\n')) {
    if (line.startsWith('@@')) inHunk = true
    else if (inHunk && line.startsWith('+')) additions++
    else if (inHunk && line.startsWith('-')) deletions++
  }
  return { additions, deletions }
}

const CONTEXT_LINES = 3

/** Unified diff of two texts: one hunk around the common prefix/suffix, 3 lines of context; '' when equal. */
export function buildUnifiedDiff(oldText: string, newText: string): string {
  const a = oldText === '' ? [] : oldText.split('\n')
  const b = newText === '' ? [] : newText.split('\n')
  let prefix = 0
  while (prefix < a.length && prefix < b.length && a[prefix] === b[prefix]) prefix++
  let suffix = 0
  while (suffix < a.length - prefix && suffix < b.length - prefix && a[a.length - 1 - suffix] === b[b.length - 1 - suffix]) suffix++
  if (prefix === a.length && prefix === b.length) return ''
  const before = Math.min(prefix, CONTEXT_LINES)
  const after = Math.min(suffix, CONTEXT_LINES)
  const start = prefix - before
  const dels = a.slice(prefix, a.length - suffix)
  const adds = b.slice(prefix, b.length - suffix)
  const tail = a.slice(a.length - suffix, a.length - suffix + after)
  const oldCount = before + dels.length + after
  const newCount = before + adds.length + after
  return [
    `@@ -${oldCount ? start + 1 : start},${oldCount} +${newCount ? start + 1 : start},${newCount} @@`,
    ...a.slice(start, prefix).map((line) => ` ${line}`),
    ...dels.map((line) => `-${line}`),
    ...adds.map((line) => `+${line}`),
    ...tail.map((line) => ` ${line}`),
  ].join('\n')
}

export interface FoldInput {
  additions: number
  deletions: number
}

/** Which files start open: small ones, until the open budget is spent. */
export function initialOpen(files: readonly FoldInput[]): boolean[] {
  let spent = 0
  return files.map((file) => {
    const size = file.additions + file.deletions
    if (size > FOLD_ABOVE_LINES || spent + size > OPEN_BUDGET_LINES) return false
    spent += size
    return true
  })
}

const IMAGE_EXT = /\.(png|gif|webp|jpe?g)$/i
const BINARY_EXT = /\.(png|gif|webp|jpe?g|aseprite|ase|psd|ogg|wav|mp3|mp4|ttf|otf|dll|zip|fbx|bin)$/i

export const isImagePath = (path: string): boolean => IMAGE_EXT.test(path)
export const isBinaryPath = (path: string): boolean => BINARY_EXT.test(path)

export const STATUS_WORD: Record<string, string> = {
  added: 'ajouté',
  removed: 'supprimé',
  modified: 'modifié',
  renamed: 'renommé',
  copied: 'copié',
  changed: 'modifié',
}
