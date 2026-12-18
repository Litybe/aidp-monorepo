import type { PrefabFieldPatch, ScriptableColumn, ScriptableRow } from './inspectTypes'

export type Edits = Record<string, Record<string, string>>

export interface SortKey {
  column: string
  descending: boolean
}

function compare(a: string, b: string): number {
  const [x, y] = [Number(a), Number(b)]
  if (a !== '' && b !== '' && !Number.isNaN(x) && !Number.isNaN(y)) return x - y
  return a.localeCompare(b)
}

/** Rows whose name, path or any field contains `search`, sorted by `sort` (`name` sorts the asset name). */
export function visibleRows(rows: ScriptableRow[], search: string, sort: SortKey | null): ScriptableRow[] {
  const needle = search.trim().toLowerCase()
  const kept = rows.filter((row) => !needle || row.name.toLowerCase().includes(needle) || row.path.toLowerCase().includes(needle) || Object.values(row.fields).some((v) => v.toLowerCase().includes(needle)))
  if (!sort) return kept
  const value = (row: ScriptableRow) => (sort.column === 'name' ? row.name : (row.fields[sort.column] ?? ''))
  return [...kept].sort((a, b) => (sort.descending ? -1 : 1) * compare(value(a), value(b)))
}

/** Records the edit of one cell; a value equal to the original removes the edit. */
export function setEdit(edits: Edits, row: ScriptableRow, column: string, value: string): Edits {
  const cells = { ...(edits[row.path] ?? {}) }
  if (value === (row.fields[column] ?? '')) delete cells[column]
  else cells[column] = value
  const next = { ...edits }
  if (Object.keys(cells).length === 0) delete next[row.path]
  else next[row.path] = cells
  return next
}

/** The patches of one row: only editable columns, one per modified cell. */
export function rowPatches(row: ScriptableRow, edits: Edits, columns: ScriptableColumn[]): PrefabFieldPatch[] {
  const cells = edits[row.path] ?? {}
  return columns.filter((c) => c.editable && c.name in cells).map((c) => ({ file_id: row.file_id, property_path: c.name, value: cells[c.name] as string }))
}
