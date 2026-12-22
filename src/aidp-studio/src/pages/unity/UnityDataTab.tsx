import { useMemo, useState } from 'react'
import { Async } from '../../components/Async'
import { BUTTON, BUTTON_PRIMARY, CARD, H2, INPUT } from '../../components/ui/classes'
import { AgentRefActions } from './AgentRefActions'
import { rowPatches, setEdit, visibleRows } from './dataTable'
import { FileTree } from './FileTree'
import type { Edits, SortKey } from './dataTable'
import type { ScriptableColumn, ScriptableRow, ScriptableTable, ScriptableTypeSummary } from './inspectTypes'
import { usePatchScriptable, useUnityScriptableTable, useUnityScriptables } from './queries'

function RowActions({ row, columns, edits, onApplied }: { row: ScriptableRow; columns: ScriptableColumn[]; edits: Edits; onApplied: (path: string) => void }) {
  const patch = usePatchScriptable()
  const patches = rowPatches(row, edits, columns)
  if (patches.length === 0) return null
  const run = (dryRun: boolean) => patch.mutate({ path: row.path, patches, dryRun }, { onSuccess: (result) => { if (!dryRun && result.applied > 0) onApplied(row.path) } })
  return (
    <div className="flex flex-col gap-1 text-xs">
      <span className="flex flex-wrap items-center gap-2">
        <span className="break-all font-mono">{row.path}</span>
        <button type="button" className={`${BUTTON} px-2 py-0.5`} disabled={patch.isPending} onClick={() => run(true)}>
          Prévisualiser diff
        </button>
        <button type="button" className={`${BUTTON_PRIMARY} px-2 py-0.5`} disabled={patch.isPending} onClick={() => run(false)}>
          Appliquer patch
        </button>
      </span>
      {patch.isError ? <span role="alert" className="text-err">{patch.error.message}</span> : null}
      {patch.data ? <pre aria-label={`Diff ${row.name}`} className="max-h-40 overflow-auto rounded bg-raised p-2 font-mono">{patch.data.dry_run ? patch.data.diff : `${patch.data.applied} champ(s) appliqué(s)`}</pre> : null}
    </div>
  )
}

function Cell({ row, column, edits, onEdit }: { row: ScriptableRow; column: ScriptableColumn; edits: Edits; onEdit: (value: string) => void }) {
  const original = row.fields[column.name] ?? ''
  const edited = edits[row.path]?.[column.name]
  if (!column.editable) return <span className="text-ink-muted">{original}</span>
  return (
    <input
      aria-label={`${row.name} ${column.name}`}
      type={column.kind === 'number' ? 'number' : 'text'}
      className={`${INPUT} w-full min-w-20 py-0.5 text-xs ${edited !== undefined ? 'border-amber-500 bg-amber-500/10' : ''}`}
      value={edited ?? original}
      onChange={(e) => onEdit(e.target.value)}
    />
  )
}

function Sheet({ table }: { table: ScriptableTable }) {
  const [search, setSearch] = useState('')
  const [sort, setSort] = useState<SortKey | null>(null)
  const [edits, setEdits] = useState<Edits>({})
  const rows = useMemo(() => visibleRows(table.rows, search, sort), [table.rows, search, sort])
  const toggle = (column: string) => setSort((s) => (s?.column === column ? (s.descending ? null : { column, descending: true }) : { column, descending: false }))
  const modified = table.rows.filter((r) => rowPatches(r, edits, table.columns).length > 0)
  const reference = (row: ScriptableRow) => ({ path: row.path, guid: row.guid, detail: `${table.script_name} ${row.name}${row.anomalies.length > 0 ? `: ${row.anomalies.join(', ')}` : ''}`, command: `aidp unity scriptable-table --project . --script ${table.script_name}` })
  return (
    <section className={`${CARD} flex min-w-0 flex-col gap-3`} aria-label={`Table ${table.script_name}`}>
      <div className="flex flex-wrap items-center gap-2">
        <h2 className={H2}>{table.script_name} ({rows.length}/{table.rows.length})</h2>
        <AgentRefActions reference={{ path: table.script_path ?? table.rows[0]?.path ?? 'Assets', guid: table.script_guid, detail: `type ScriptableObject ${table.script_name}, ${table.rows.length} assets`, command: `aidp unity scriptable-table --project . --script ${table.script_name}` }} />
        <input className={`${INPUT} ml-auto w-56`} aria-label="Filtrer les lignes" placeholder="Filtrer" value={search} onChange={(e) => setSearch(e.target.value)} />
      </div>
      <FileTree
        items={rows}
        storageKey="data"
        ariaLabel={`Arbre ${table.script_name}`}
        primaryHeader="Asset"
        preserveFileOrder
        getLabel={(row) => row.name}
        gridTemplateColumns={`minmax(180px,1fr) ${table.columns.map(() => 'minmax(88px,auto)').join(' ')} 68px auto`}
        toolbar={
          <div className="flex flex-wrap items-center gap-1 text-[11px]">
            {['name', ...table.columns.map((c) => c.name)].map((name) => (
              <button key={name} type="button" className={`${BUTTON} px-1.5 py-0.5 text-[11px]`} onClick={() => toggle(name)}>
                {name}{sort?.column === name ? (sort.descending ? ' ↓' : ' ↑') : ''}
              </button>
            ))}
          </div>
        }
        columns={[
          ...table.columns.map((column) => ({
            key: column.name,
            label: column.name,
            className: 'whitespace-nowrap',
            renderFile: (row: ScriptableRow) => (
              <Cell row={row} column={column} edits={edits} onEdit={(value) => setEdits((current) => setEdit(current, row, column.name, value))} />
            ),
          })),
          {
            key: 'anomalies',
            label: 'Anom.',
            headerClassName: 'text-right',
            className: 'text-right whitespace-nowrap',
            renderFile: (row: ScriptableRow) =>
              row.anomalies.length > 0 ? (
                <span className="rounded-xs bg-accent-soft px-1 text-accent tabular-nums" title={row.anomalies.join('\n')}>
                  {row.anomalies.length}
                </span>
              ) : null,
          },
          {
            key: 'actions',
            label: '',
            className: 'whitespace-nowrap',
            renderFile: (row: ScriptableRow) => <AgentRefActions reference={reference(row)} />,
          },
        ]}
      />
      {modified.map((row) => (
        <RowActions key={row.path} row={row} columns={table.columns} edits={edits} onApplied={(path) => setEdits((current) => { const next = { ...current }; delete next[path]; return next })} />
      ))}
    </section>
  )
}

function Selected({ script }: { script: string }) {
  const query = useUnityScriptableTable(script)
  return (
    <Async query={query} what="Table ScriptableObject">
      {(table) => <Sheet key={table.script_guid} table={table} />}
    </Async>
  )
}

/** The table of one ScriptableObject type, named by its script GUID or class name (a chat card). */
export function UnityDataDetail({ script }: { script: string }) {
  const query = useUnityScriptables()
  return (
    <Async query={query} what="ScriptableObjects du projet Unity">
      {(types: ScriptableTypeSummary[]) => {
        const type = types.find((t) => t.script_guid === script || t.script_name === script)
        return type ? <Selected script={type.script_guid} /> : <p className="text-sm text-ink-muted">Type ScriptableObject introuvable : <span className="font-mono text-xs">{script}</span></p>
      }}
    </Async>
  )
}

export function UnityDataTab({ initial = null }: { initial?: string | null }) {
  const query = useUnityScriptables()
  const [selected, setSelected] = useState<string | null>(initial)
  return (
    <Async query={query} what="ScriptableObjects du projet Unity">
      {(types: ScriptableTypeSummary[]) => (
        <div className="grid gap-4 @3xl:grid-cols-[1fr_3fr]">
          <section className={CARD} aria-label="Types ScriptableObject">
            <h2 className={H2}>Types ({types.length})</h2>
            <ul className="flex max-h-[36rem] flex-col gap-1 overflow-auto">
              {types.map((type) => (
                <li key={type.script_guid}>
                  <button type="button" aria-current={type.script_guid === selected} className="w-full rounded px-1 py-1 text-left hover:bg-raised aria-[current=true]:bg-raised" onClick={() => setSelected(type.script_guid)}>
                    <span className="block text-sm">{type.script_name}</span>
                    <span className="flex flex-wrap gap-2 text-[11px] text-ink-muted">
                      <span>{type.count} assets</span>
                      {type.anomaly_count > 0 ? <span className="text-amber-500">{type.anomaly_count} anomalies</span> : null}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </section>
          {selected ? <Selected script={selected} /> : <p className="text-sm text-ink-muted">Choisis un type.</p>}
        </div>
      )}
    </Async>
  )
}
