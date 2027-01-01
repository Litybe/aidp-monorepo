import { Button } from '../../components/ui/Button'
import { useMemo, useState } from 'react'
import { Async } from '../../components/Async'
import { CARD, H2 } from '../../components/ui/classes'
import { AgentRefActions } from './AgentRefActions'
import { FileTree } from './FileTree'
import type { LdtkLevel, LdtkMap, SceneSummary, ScenesReport } from './inspectTypes'
import { useUnityScenes } from './queries'
import { layerUsage, levelRect, lightBudget, mapFit } from './scenesView'

const MAP_W = 640
const MAP_H = 360
const BUDGET_CLASS = { ok: 'bg-ok/20 text-ok', warn: 'bg-warn/20 text-warn', err: 'bg-err/20 text-err' } as const
const COMMAND = 'aidp unity scenes --project .'

function SortingLayers({ report, onPick, picked }: { report: ScenesReport; onPick: (name: string | null) => void; picked: string | null }) {
  const usage = layerUsage(report)
  const max = Math.max(1, ...usage.map((l) => l.total))
  return (
    <section className={CARD} aria-label="Sorting Layers">
      <h2 className={H2}>Sorting Layers ({usage.length})</h2>
      <ol className="flex flex-col gap-1">
        {usage.map((layer, i) => (
          <li key={layer.name}>
            <Button variant="bare" aria-current={layer.name === picked} className="flex w-full items-center gap-2 rounded px-1 py-0.5 text-left text-xs hover:bg-raised aria-[current=true]:bg-raised" onClick={() => onPick(layer.name === picked ? null : layer.name)}>
              <span className="w-5 text-ink-faint">{i}</span>
              <span className="w-28 shrink-0 truncate">{layer.name}</span>
              <span className="w-24 shrink-0 truncate font-mono text-ink-muted">{layer.unique_id ?? 'non déclaré'}</span>
              <span className="h-2 flex-1 rounded bg-raised"><span className="block h-2 rounded bg-accent" style={{ width: `${(layer.total / max) * 100}%` }} /></span>
              <span className="w-10 text-right">{layer.total}</span>
            </Button>
          </li>
        ))}
      </ol>
    </section>
  )
}

function SceneTable({ scenes, layer }: { scenes: SceneSummary[]; layer: string | null }) {
  const [open, setOpen] = useState<string | null>(null)
  return (
    <section className={`${CARD} overflow-x-auto`} aria-label="Scenes">
      <h2 className={H2}>Scenes ({scenes.length})</h2>
      <table className="w-full text-left text-xs">
        <thead>
          <tr className="text-ink-muted">
            {['Scene', 'GameObjects', 'Sprites', 'Tilemaps', 'Light2D', 'Missing', ''].map((h) => (
              <th key={h} className="whitespace-nowrap px-1 py-1">{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {scenes.map((scene) => {
            const budget = lightBudget(scene.light2d_count)
            return (
              <tr key={scene.path} className="border-t border-line align-top">
                <td className="whitespace-nowrap px-1 py-1">
                  <Button variant="bare" className="whitespace-nowrap text-left font-mono hover:underline" onClick={() => setOpen(open === scene.path ? null : scene.path)}>{scene.path}</Button>
                  {scene.error ? <p className="text-[11px] text-err">{scene.error}</p> : null}
                  {open === scene.path || layer ? (
                    <ul className="mt-1 text-[11px] text-ink-muted">
                      {Object.entries(scene.sorting_layer_usage).filter(([name]) => !layer || name === layer).map(([name, count]) => <li key={name}>{name}: {count}</li>)}
                    </ul>
                  ) : null}
                </td>
                <td className="px-1 py-1">{scene.game_object_count}</td>
                <td className="px-1 py-1">{scene.sprite_renderer_count}</td>
                <td className="px-1 py-1">{scene.tilemap_count}</td>
                <td className="px-1 py-1"><span className={`rounded px-1 ${BUDGET_CLASS[budget]}`} data-budget={budget}>{scene.light2d_count}</span></td>
                <td className={`px-1 py-1 ${scene.missing_script_count > 0 ? 'text-err' : ''}`}>{scene.missing_script_count}</td>
                <td className="px-1 py-1"><AgentRefActions reference={{ path: scene.path, guid: scene.guid, detail: `${scene.light2d_count} Light2D, ${scene.missing_script_count} missing script(s)`, command: COMMAND }} /></td>
              </tr>
            )
          })}
        </tbody>
      </table>
    </section>
  )
}

function LdtkView({ map }: { map: LdtkMap }) {
  const [picked, setPicked] = useState<number | null>(null)
  const fit = useMemo(() => mapFit(map.levels, MAP_W, MAP_H), [map.levels])
  const byUid = useMemo(() => new Map(map.levels.map((l) => [l.uid, l])), [map.levels])
  const level: LdtkLevel | undefined = picked === null ? undefined : byUid.get(picked)
  const center = (l: LdtkLevel) => ({ x: (l.world_x + l.px_wid / 2) * fit.scale + fit.ox, y: (l.world_y + l.px_hei / 2) * fit.scale + fit.oy })
  if (map.error) return <p role="alert" className="text-sm text-err">{map.path} : {map.error}</p>
  return (
    <div className="grid gap-3 @3xl:grid-cols-[2fr_1fr]">
      <svg viewBox={`0 0 ${MAP_W} ${MAP_H}`} role="img" aria-label="Mini-carte LDtk" className="w-full rounded border border-line bg-raised">
        {map.levels.flatMap((l) => l.neighbours.map((uid) => ({ l, other: byUid.get(uid) }))).map(({ l, other }) => {
          if (!other || other.uid < l.uid) return null
          const [a, b] = [center(l), center(other)]
          return <line key={`${l.uid}-${other.uid}`} x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke="#a1a1aa" strokeDasharray="4 3" />
        })}
        {map.levels.map((l) => {
          const r = levelRect(l)
          return (
            <g key={l.uid} onClick={() => setPicked(l.uid)} className="cursor-pointer">
              <rect x={r.x * fit.scale + fit.ox} y={r.y * fit.scale + fit.oy} width={r.w * fit.scale} height={r.h * fit.scale} fill={l.bg_color ?? '#27272a'} fillOpacity="0.85" stroke={picked === l.uid ? '#facc15' : '#71717a'} strokeWidth={picked === l.uid ? 2.5 : 1} />
              <text x={r.x * fit.scale + fit.ox + 3} y={r.y * fit.scale + fit.oy + 11} fontSize="9" fill="#fafafa">{l.identifier}</text>
            </g>
          )
        })}
      </svg>
      <section className="rounded border border-line p-2 text-xs" aria-label="Room LDtk">
        {level ? (
          <div className="flex flex-col gap-1">
            <p className="flex flex-wrap items-center gap-2"><strong>{level.identifier}</strong><AgentRefActions reference={{ path: map.path, detail: `room ${level.identifier} (uid ${level.uid}) ${level.px_wid}x${level.px_hei} px, ${level.entity_count} entités, ${level.light_entity_count} lumières`, command: COMMAND }} /></p>
            <p>{level.px_wid} × {level.px_hei} px · monde ({level.world_x}, {level.world_y})</p>
            <p>Voisins : {level.neighbours.map((uid) => byUid.get(uid)?.identifier ?? uid).join(', ') || 'aucun'}</p>
            <p>{level.entity_count} entités · {level.light_entity_count} lumières</p>
          </div>
        ) : (
          <p className="text-ink-muted">Clique une room.</p>
        )}
      </section>
    </div>
  )
}

function Maps({ maps }: { maps: LdtkMap[] }) {
  const [path, setPath] = useState(maps[0]?.path ?? '')
  const map = maps.find((m) => m.path === path) ?? maps[0]
  if (!map) return <p className="text-sm text-ink-muted">Aucune map LDtk.</p>
  return (
    <section className={`${CARD} flex flex-col gap-3`} aria-label="Maps LDtk">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className={H2}>Maps LDtk ({maps.length})</h2>
        <span className="text-xs text-ink-muted">{map.levels.length} rooms · {map.world_layout ?? '?'} · grille {map.default_grid_size ?? '?'} · {map.entity_defs.length} entités</span>
      </div>
      <div className="grid gap-3 lg:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]">
        <FileTree
          items={maps}
          storageKey="scenes-ldtk"
          ariaLabel="Arbre des maps LDtk"
          selected={map.path}
          onSelect={(m) => setPath(m.path)}
          searchPlaceholder="Rechercher une map"
          maxHeightClass="max-h-[24rem]"
          renderBadges={(m) => (
            <span className="text-[10px] text-ink-faint tabular-nums">{m.levels.length} r.</span>
          )}
        />
        <div className="flex min-w-0 flex-col gap-1.5">
          <p className="truncate font-mono text-xs text-ink-muted" title={map.path}>
            {map.path.split(/[\\/]/).pop() ?? map.path}
          </p>
          <LdtkView key={map.path} map={map} />
        </div>
      </div>
    </section>
  )
}

export function UnityScenesTab() {
  const query = useUnityScenes()
  const [layer, setLayer] = useState<string | null>(null)
  return (
    <Async query={query} what="Scenes du projet Unity">
      {(report) => (
        <div className="flex flex-col gap-4">
          <SortingLayers report={report} picked={layer} onPick={setLayer} />
          <SceneTable scenes={report.scenes} layer={layer} />
          <Maps maps={report.ldtk_maps} />
        </div>
      )}
    </Async>
  )
}
