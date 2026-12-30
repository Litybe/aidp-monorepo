import { Kpi } from './Kpi'
import { Button } from '../../components/ui/Button'
import { Select, TextInput } from '../../components/ui/Fields'
import { useMemo, useState } from 'react'
import { Async } from '../../components/Async'
import { CARD, H2 } from '../../components/ui/classes'
import { AgentRefActions, depsCommand } from './AgentRefActions'
import type { HealthIssue, IssueKind, IssueSeverity, UnityHealthReport } from './inspectTypes'
import { useUnityDeps, useUnityHealth } from './queries'
import { formatBytes } from '../../lib/format'

const KIND_LABELS: Record<IssueKind, string> = {
  missing_script: 'Script manquant',
  broken_guid: 'GUID cassé',
  pixel_art_import: 'Import pixel art',
  audio_import: 'Import audio',
  unused_asset: 'Asset orphelin',
}
/** Rows drawn at once: a whole project's issues take seconds to lay out on a phone. */
const ROWS_STEP = 100
const SEVERITY_TONE: Record<IssueSeverity, string> = { error: 'text-err', warning: 'text-warn', info: 'text-ink-muted' }

function PathButton({ path, onPick }: { path: string; onPick: (path: string) => void }) {
  return (
    <Button variant="bare" className="break-all text-left font-mono text-xs hover:underline" onClick={() => onPick(path)}>
      {path}
    </Button>
  )
}

/** « Dépendances GUID »: who references the asset, and what it depends on. */
function DepsPanel({ path, onPick }: { path: string; onPick: (path: string) => void }) {
  const query = useUnityDeps(path)
  return (
    <section className="rounded-card border border-line bg-card p-3" aria-label="Dépendances GUID">
      <h2 className={H2}>Dépendances GUID</h2>
      <Async query={query} what="Dépendances de l'asset">
        {(deps) => (
          <div className="flex flex-col gap-3 text-sm">
            <ul className="flex flex-col gap-0.5">
              <li className="text-xs text-ink-muted">Référencé par ({deps.referenced_by.length})</li>
              {deps.referenced_by.map((item) => (
                <li key={item}>
                  <PathButton path={item} onPick={onPick} />
                </li>
              ))}
            </ul>
            <p className="font-mono text-xs font-semibold break-all">
              ← {deps.asset_path} <span className="text-ink-faint">{deps.guid}</span>
            </p>
            <ul className="flex flex-col gap-0.5">
              <li className="text-xs text-ink-muted">Dépend de ({deps.references.length})</li>
              {deps.references.map((item) => (
                <li key={item}>
                  <PathButton path={item} onPick={onPick} />
                </li>
              ))}
            </ul>
            <AgentRefActions reference={{ path: deps.asset_path, guid: deps.guid, detail: `${deps.referenced_by.length} référence(s) entrante(s), ${deps.references.length} sortante(s)`, command: depsCommand(deps.asset_path) }} />
          </div>
        )}
      </Async>
    </section>
  )
}

function IssueTable({ issues, onPick }: { issues: HealthIssue[]; onPick: (path: string) => void }) {
  const [limit, setLimit] = useState(ROWS_STEP)
  if (issues.length === 0) return <p className="text-ink-muted">Aucun résultat.</p>
  const rest = issues.length - limit
  return (
    <>
      <table className="w-full text-left text-xs">
        <thead className="text-ink-muted">
          <tr>
            <th className="py-1 pr-2">Type</th>
            <th className="py-1 pr-2">Asset</th>
            <th className="py-1 pr-2">Détail</th>
            <th className="py-1" />
          </tr>
        </thead>
        <tbody>
          {issues.slice(0, limit).map((issue, index) => (
            <tr key={`${issue.kind}:${issue.path}:${index}`} className="border-t border-line align-top">
              <td className={`py-1 pr-2 whitespace-nowrap ${SEVERITY_TONE[issue.severity]}`}>{KIND_LABELS[issue.kind]}</td>
              <td className="py-1 pr-2">
                <PathButton path={issue.path} onPick={onPick} />
                {issue.size_bytes > 0 ? <span className="ml-1 text-ink-faint">{formatBytes(issue.size_bytes)}</span> : null}
              </td>
              <td className="py-1 pr-2 text-ink-soft">{issue.message}</td>
              <td className="py-1 whitespace-nowrap">
                <AgentRefActions
                  reference={{ path: issue.path, guid: issue.guid, detail: `${KIND_LABELS[issue.kind]} (${issue.severity}): ${issue.message}`, command: 'aidp unity health --project .' }}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {rest > 0 ? (
        <Button size="sm" className="mt-2 min-h-11" onClick={() => setLimit(limit + ROWS_STEP)}>
          Afficher {Math.min(ROWS_STEP, rest)} de plus ({rest} restants)
        </Button>
      ) : null}
    </>
  )
}

function HealthReport({ report }: { report: UnityHealthReport }) {
  const [severity, setSeverity] = useState('all')
  const [kind, setKind] = useState('all')
  const [search, setSearch] = useState('')
  const [picked, setPicked] = useState<string | null>(null)
  const issues = useMemo(() => {
    const needle = search.trim().toLowerCase()
    return report.issues.filter(
      (issue) =>
        (severity === 'all' || issue.severity === severity) &&
        (kind === 'all' || issue.kind === kind) &&
        (!needle || issue.path.toLowerCase().includes(needle) || issue.message.toLowerCase().includes(needle)),
    )
  }, [report.issues, severity, kind, search])
  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3 @lg:grid-cols-4">
        <Kpi label="Total assets" value={report.total_assets} />
        <Kpi label="Erreurs" value={report.summary.errors} tone={report.summary.errors ? 'text-err' : ''} />
        <Kpi label="Warnings" value={report.summary.warnings} tone={report.summary.warnings ? 'text-warn' : ''} />
        <Kpi label={`Orphelins (${report.summary.unused_total})`} value={formatBytes(report.summary.unused_bytes)} />
      </div>
      <div className="flex flex-wrap gap-2">
        <Select aria-label="Sévérité" value={severity} onChange={(event) => setSeverity(event.target.value)}>
          <option value="all">Toutes sévérités</option>
          <option value="error">Erreurs</option>
          <option value="warning">Warnings</option>
          <option value="info">Infos</option>
        </Select>
        <Select aria-label="Type" value={kind} onChange={(event) => setKind(event.target.value)}>
          <option value="all">Tous types</option>
          {Object.entries(KIND_LABELS).map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </Select>
        <TextInput className="min-w-48 flex-1" aria-label="Recherche" placeholder="Rechercher un asset ou un message" value={search} onChange={(event) => setSearch(event.target.value)} />
      </div>
      <div className="grid gap-4 @3xl:grid-cols-[2fr_1fr]">
        <section className={`${CARD} overflow-x-auto`} aria-label="Problèmes">
          <h2 className={H2}>Problèmes ({issues.length})</h2>
          <IssueTable issues={issues} onPick={setPicked} />
        </section>
        {picked ? <DepsPanel path={picked} onPick={setPicked} /> : (
          <p className="h-fit rounded-card border border-line bg-card p-3 text-sm text-ink-muted">Clique un asset pour voir ses dépendances GUID.</p>
        )}
      </div>
    </div>
  )
}

/** Static health of `Assets/`: missing scripts, broken GUIDs, import settings, orphans. */
export function UnityHealthTab() {
  const query = useUnityHealth()
  return (
    <Async query={query} what="Santé du projet Unity">
      {(report) => <HealthReport report={report} />}
    </Async>
  )
}
