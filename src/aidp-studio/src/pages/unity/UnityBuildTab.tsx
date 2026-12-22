import { Button } from '../../components/ui/Button'
import { Select, TextInput } from '../../components/ui/Fields'
import { useState } from 'react'
import type { FormEvent } from 'react'
import { Async } from '../../components/Async'
import { CARD, H2 } from '../../components/ui/classes'
import { AgentRefActions } from './AgentRefActions'
import { FileTree } from './FileTree'
import type { BuildReport, ProfilerSnapshot } from './inspectTypes'
import { FRAME_BUDGET_MS, frameTone, sparkline } from './paletteBuild'
import { useRecordProfiler, useUnityBuild } from './queries'
import { formatBytes } from '../../lib/format'

const COMMAND = 'aidp unity build --project .'
const CHART_W = 640
const CHART_H = 120
const CATEGORY_COLORS: Record<string, string> = {
  Textures: '#38bdf8',
  Audio: '#a78bfa',
  Prefabs: '#34d399',
  Scenes: '#facc15',
  Animations: '#fb923c',
  Maps: '#f472b6',
  Scripts: '#94a3b8',
  Data: '#22d3ee',
  Materials: '#c084fc',
  Other: '#71717a',
}
const TONE_CLASS = { ok: 'text-ok', warn: 'text-warn', err: 'text-err' } as const

function Kpi({ label, value, detail, tone = '' }: { label: string; value: string | number; detail?: string | undefined; tone?: string }) {
  return (
    <div className={CARD}>
      <p className="text-xs text-ink-muted">{label}</p>
      <p className={`text-xl font-semibold ${tone}`}>{value}</p>
      {detail ? <p className="text-[11px] text-ink-muted">{detail}</p> : null}
    </div>
  )
}

function Footprint({ report }: { report: BuildReport }) {
  return (
    <section className={`${CARD} flex flex-col gap-3`} aria-label="Répartition par catégorie">
      <h2 className={H2}>Répartition par catégorie</h2>
      <div className="flex h-4 overflow-hidden rounded bg-raised" role="img" aria-label="Barre empilée des catégories">
        {report.categories.filter((c) => c.bytes > 0).map((c) => (
          <span key={c.category} title={`${c.category} ${formatBytes(c.bytes)}`} style={{ width: `${c.share_pct}%`, backgroundColor: CATEGORY_COLORS[c.category] ?? '#71717a' }} />
        ))}
      </div>
      <div className="grid gap-4 overflow-x-auto @3xl:grid-cols-2">
        <table className="w-full text-left text-xs">
          <thead>
            <tr className="text-ink-muted">{['Catégorie', 'Fichiers', 'Poids', 'Part'].map((h) => <th key={h} className="whitespace-nowrap px-1 py-1">{h}</th>)}</tr>
          </thead>
          <tbody>
            {report.categories.map((c) => (
              <tr key={c.category} className="border-t border-line">
                <td className="whitespace-nowrap px-1 py-1"><span className="mr-2 inline-block h-2 w-2 rounded-full" style={{ backgroundColor: CATEGORY_COLORS[c.category] ?? '#71717a' }} />{c.category}</td>
                <td className="px-1 py-1">{c.count}</td>
                <td className="whitespace-nowrap px-1 py-1">{formatBytes(c.bytes)}</td>
                <td className="px-1 py-1">{c.share_pct} %</td>
              </tr>
            ))}
          </tbody>
        </table>
        <table className="w-full text-left text-xs">
          <thead>
            <tr className="text-ink-muted">{['Dossier', 'Fichiers', 'Poids', 'Part'].map((h) => <th key={h} className="whitespace-nowrap px-1 py-1">{h}</th>)}</tr>
          </thead>
          <tbody>
            {report.top_folders.map((f) => (
              <tr key={f.path} className="border-t border-line">
                <td className="whitespace-nowrap px-1 py-1 font-mono">{f.path}</td>
                <td className="px-1 py-1">{f.count}</td>
                <td className="whitespace-nowrap px-1 py-1">{formatBytes(f.bytes)}</td>
                <td className="px-1 py-1">{f.share_pct} %</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  )
}

function HeavyAssets({ report }: { report: BuildReport }) {
  const [filter, setFilter] = useState<'all' | 'unused'>('all')
  const rows = report.top_assets.filter((a) => filter === 'all' || a.is_unused)
  return (
    <section className={`${CARD} overflow-x-auto`} aria-label="Plus gros assets">
      <div className="mb-2 flex flex-wrap items-center gap-2">
        <h2 className="text-sm font-semibold">Top {report.top_assets.length} plus gros assets</h2>
        <Select className="py-0.5 text-xs" aria-label="Filtrer les assets" value={filter} onChange={(e) => setFilter(e.target.value as 'all' | 'unused')}>
          <option value="all">Tous</option>
          <option value="unused">Orphelins</option>
        </Select>
      </div>
      <FileTree
        items={rows}
        storageKey="build-assets"
        ariaLabel="Arbre des plus gros assets"
        emptyMessage="Aucun asset."
        primaryHeader="Assets / dossiers"
        gridTemplateColumns="minmax(180px,1fr) 92px 84px auto"
        getBytes={(asset) => asset.size_bytes}
        defaultSort={{ field: 'size', dir: 'desc' }}
        renderBadges={(asset) =>
          asset.is_unused ? (
            <span className="rounded-xs border border-line-strong px-1 text-[10px] text-ink-muted">Orphelin</span>
          ) : null
        }
        columns={[
          {
            key: 'category',
            label: 'Catégorie',
            className: 'whitespace-nowrap text-ink-muted',
            renderFile: (asset) => asset.category,
          },
          {
            key: 'size',
            label: 'Taille',
            headerClassName: 'text-right',
            className: 'whitespace-nowrap text-right font-mono text-[11px] tabular-nums',
            renderFile: (asset) => formatBytes(asset.size_bytes),
            renderFolder: (folder) => <span className="text-ink-faint">{formatBytes(folder.bytes)}</span>,
          },
          {
            key: 'actions',
            label: '',
            className: 'whitespace-nowrap',
            renderFile: (asset) => (
              <AgentRefActions
                reference={{
                  path: asset.path,
                  guid: asset.guid,
                  detail: `${formatBytes(asset.size_bytes)}${asset.is_unused ? ', orphelin' : ''}`,
                  command: COMMAND,
                }}
              />
            ),
          },
        ]}
      />
    </section>
  )
}

function Chart({ title, values, unit, ceiling }: { title: string; values: number[]; unit: string; ceiling?: number }) {
  const line = sparkline(values, CHART_W, CHART_H, ceiling)
  return (
    <figure className="min-w-0">
      <figcaption className="text-xs text-ink-muted">{title}{values.length > 0 ? ` · dernier ${values[values.length - 1]?.toFixed(1)} ${unit}` : ''}</figcaption>
      <svg viewBox={`0 0 ${CHART_W} ${CHART_H}`} role="img" aria-label={title} className="w-full rounded border border-line bg-raised">
        {ceiling ? <line x1="0" x2={CHART_W} y1={line.yOf(ceiling)} y2={line.yOf(ceiling)} stroke="#facc15" strokeDasharray="4 3" data-testid="threshold" /> : null}
        <path d={line.path} fill="none" stroke="#38bdf8" strokeWidth="2" />
        {line.points.map((p, i) => <circle key={i} cx={p.x} cy={p.y} r="2.5" fill="#38bdf8" />)}
      </svg>
    </figure>
  )
}

function RecordForm() {
  const record = useRecordProfiler()
  const [label, setLabel] = useState('')
  const [fields, setFields] = useState({ frame: '', gc: '', fps: '', memory: '', draws: '' })
  const set = (key: keyof typeof fields) => (e: { target: { value: string } }) => setFields((current) => ({ ...current, [key]: e.target.value }))
  const number = (text: string) => (text.trim() === '' ? undefined : Number(text))
  const submit = (event: FormEvent) => {
    event.preventDefault()
    const frame = number(fields.frame)
    const gc = number(fields.gc)
    if (frame === undefined || gc === undefined || !(frame >= 0) || !(gc >= 0)) return
    const fps = number(fields.fps)
    const memory = number(fields.memory)
    const draws = number(fields.draws)
    record.mutate({ label: label || 'manuel', frame_time_ms: frame, gc_alloc_kb: gc, ...(fps !== undefined ? { fps } : {}), ...(memory !== undefined ? { memory_mb: memory } : {}), ...(draws !== undefined ? { draw_calls: draws } : {}) }, { onSuccess: () => setFields({ frame: '', gc: '', fps: '', memory: '', draws: '' }) })
  }
  const field = (key: keyof typeof fields, name: string, required = false) => (
    <TextInput className="w-28" aria-label={name} placeholder={name} type="number" min={0} step="any" required={required} value={fields[key]} onChange={set(key)} />
  )
  return (
    <form className="flex flex-wrap items-center gap-2 text-xs" onSubmit={submit} aria-label="Ajouter un relevé">
      <TextInput className="w-36" aria-label="Label" placeholder="Label" value={label} onChange={(e) => setLabel(e.target.value)} />
      {field('frame', 'Frame ms', true)}
      {field('gc', 'GC Ko', true)}
      {field('fps', 'FPS')}
      {field('memory', 'Mémoire Mo')}
      {field('draws', 'Draw calls')}
      <Button type="submit" variant="primary" size="sm" disabled={record.isPending}>Ajouter</Button>
      {record.isError ? <span role="alert" className="text-err">{record.error.message}</span> : null}
    </form>
  )
}

function Profiler({ snapshots }: { snapshots: ProfilerSnapshot[] }) {
  const recent = [...snapshots].reverse().slice(0, 20)
  return (
    <section className={`${CARD} flex flex-col gap-3`} aria-label="Profiler Trends">
      <h2 className={H2}>Profiler Trends ({snapshots.length})</h2>
      <div className="grid gap-3 @3xl:grid-cols-2">
        <Chart title="Frame Time (ms, seuil 16.6 ms = 60 FPS)" values={snapshots.map((s) => s.frame_time_ms)} unit="ms" ceiling={FRAME_BUDGET_MS} />
        <Chart title="GC Alloc (Ko)" values={snapshots.map((s) => s.gc_alloc_kb)} unit="Ko" />
      </div>
      <RecordForm />
      <p className="text-[11px] text-ink-muted">Les agents ajoutent un relevé avec l&apos;outil MCP <code>unity_profiler_record</code>.</p>
      <div className="overflow-x-auto">
        <table className="w-full text-left text-xs">
          <thead>
            <tr className="text-ink-muted">{['Date', 'Label', 'Frame ms', 'GC Ko', 'FPS', 'Mémoire Mo', 'Draw calls'].map((h) => <th key={h} className="whitespace-nowrap px-1 py-1">{h}</th>)}</tr>
          </thead>
          <tbody>
            {recent.map((s) => (
              <tr key={`${s.timestamp}-${s.label}`} className="border-t border-line">
                <td className="whitespace-nowrap px-1 py-1">{s.timestamp.replace('T', ' ').slice(0, 19)}</td>
                <td className="whitespace-nowrap px-1 py-1">{s.label}</td>
                <td className={`px-1 py-1 ${TONE_CLASS[frameTone(s.frame_time_ms)]}`}>{s.frame_time_ms.toFixed(1)}</td>
                <td className="px-1 py-1">{s.gc_alloc_kb.toFixed(1)}</td>
                <td className="px-1 py-1">{s.fps ?? '-'}</td>
                <td className="px-1 py-1">{s.memory_mb ?? '-'}</td>
                <td className="px-1 py-1">{s.draw_calls ?? '-'}</td>
              </tr>
            ))}
          </tbody>
        </table>
        {snapshots.length === 0 ? <p className="text-sm text-ink-muted">Aucun relevé.</p> : null}
      </div>
    </section>
  )
}

export function UnityBuildTab() {
  const query = useUnityBuild()
  return (
    <Async query={query} what="Build du projet Unity">
      {({ report, profiler_snapshots }) => {
        const enabled = report.build_scenes.filter((s) => s.enabled).length
        return (
          <div className="flex flex-col gap-4">
            <div className="grid gap-3 @sm:grid-cols-2 @3xl:grid-cols-5">
              <Kpi label="Poids Assets/" value={formatBytes(report.total_bytes)} detail={`${report.total_assets} fichiers`} />
              <Kpi label="Orphelins récupérables" value={formatBytes(report.unused_bytes)} detail={`${report.unused_assets} assets`} tone={report.unused_assets > 0 ? 'text-warn' : ''} />
              <Kpi label="Version Unity" value={report.unity_version ?? 'inconnue'} />
              <Kpi label="Scènes build actives" value={`${enabled}/${report.build_scenes.length}`} />
              <Kpi label="LastBuild.buildreport" value={report.has_build_report ? 'présent' : 'absent'} detail={report.build_report_size_bytes !== null ? `${formatBytes(report.build_report_size_bytes)}${report.last_build?.build_target ? ` · ${report.last_build.build_target}` : ''}` : undefined} />
            </div>
            <Footprint report={report} />
            <HeavyAssets report={report} />
            <Profiler snapshots={profiler_snapshots} />
          </div>
        )
      }}
    </Async>
  )
}
