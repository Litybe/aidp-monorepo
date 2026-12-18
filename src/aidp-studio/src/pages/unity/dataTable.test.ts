import { rowPatches, setEdit, visibleRows } from './dataTable'
import type { ScriptableColumn, ScriptableRow } from './inspectTypes'

const row = (name: string, reward: string): ScriptableRow => ({ path: `Assets/${name}.asset`, guid: name, name, file_id: '11400000', fields: { reward, title: `T ${name}` }, anomalies: [] })
const ROWS = [row('B', '10'), row('A', '9'), row('C', '100')]
const COLUMNS: ScriptableColumn[] = [
  { name: 'reward', kind: 'number', editable: true },
  { name: 'title', kind: 'string', editable: true },
  { name: 'steps', kind: 'list', editable: false },
]

describe('data table helpers', () => {
  it('sorts numbers numerically and text alphabetically', () => {
    expect(visibleRows(ROWS, '', { column: 'reward', descending: false }).map((r) => r.name)).toEqual(['A', 'B', 'C'])
    expect(visibleRows(ROWS, '', { column: 'reward', descending: true }).map((r) => r.name)).toEqual(['C', 'B', 'A'])
    expect(visibleRows(ROWS, '', { column: 'name', descending: false }).map((r) => r.name)).toEqual(['A', 'B', 'C'])
  })

  it('filters on name, path and field values', () => {
    expect(visibleRows(ROWS, 't b', null).map((r) => r.name)).toEqual(['B'])
    expect(visibleRows(ROWS, '100', null).map((r) => r.name)).toEqual(['C'])
  })

  it('tracks edits and drops them when the value is restored', () => {
    const edited = setEdit({}, ROWS[0] as ScriptableRow, 'reward', '11')
    expect(edited).toEqual({ 'Assets/B.asset': { reward: '11' } })
    expect(setEdit(edited, ROWS[0] as ScriptableRow, 'reward', '10')).toEqual({})
  })

  it('builds one patch per edited editable cell', () => {
    const edits = { 'Assets/B.asset': { reward: '11', steps: 'x' } }
    expect(rowPatches(ROWS[0] as ScriptableRow, edits, COLUMNS)).toEqual([{ file_id: '11400000', property_path: 'reward', value: '11' }])
    expect(rowPatches(ROWS[1] as ScriptableRow, edits, COLUMNS)).toEqual([])
  })
})
