import { useEffect, useMemo, useRef, useState } from 'react'
import { Async } from '../../components/Async'
import { BUTTON, BUTTON_PRIMARY, CARD, H2, INPUT } from '../../components/ui/classes'
import { AgentRefActions } from './AgentRefActions'
import type { PrefabDetail, PrefabField, PrefabGizmo2D, PrefabNode, PrefabSummary } from './inspectTypes'
import { buildPatches, diffLines, gizmoSize, hitGizmo, patchCommand, unityRectToCanvas, worldPosition, type FieldEdit } from './prefabAnim'
import { usePatchPrefab, useUnityPrefab, useUnityPrefabs } from './queries'
import { useUnityImages } from './useUnityImages'

const CANVAS_W = 640
const CANVAS_H = 400
const COLLIDER = '#22c55e'
const TRIGGER = '#f59e0b'
const SELECTED = '#38bdf8'
const AXES = ['x', 'y', 'z'] as const

interface View {
  zoom: number
  ox: number
  oy: number
}

interface Layers {
  sprites: boolean
  colliders: boolean
  pivots: boolean
}

function badge(label: string, tone: string) {
  return <span className={`rounded border border-line px-1 text-[11px] ${tone}`}>{label}</span>
}

function drawScene(ctx: CanvasRenderingContext2D, view: View, detail: PrefabDetail, images: Map<string, ImageBitmap>, layers: Layers, selected: string | null) {
  const px = (wx: number) => view.ox + wx * view.zoom
  const py = (wy: number) => view.oy - wy * view.zoom
  ctx.clearRect(0, 0, CANVAS_W, CANVAS_H)
  ctx.imageSmoothingEnabled = false
  ctx.strokeStyle = 'rgba(128,128,128,0.35)'
  ctx.beginPath()
  ctx.moveTo(0, py(0))
  ctx.lineTo(CANVAS_W, py(0))
  ctx.moveTo(px(0), 0)
  ctx.lineTo(px(0), CANVAS_H)
  ctx.stroke()
  const sprites = detail.gizmos.filter((gizmo) => gizmo.kind === 'sprite').sort((a, b) => a.sorting_order - b.sorting_order)
  if (layers.sprites) {
    for (const gizmo of sprites) {
      const image = gizmo.sprite ? images.get(gizmo.sprite.texture_path) : undefined
      if (!image || !gizmo.sprite) continue
      const [width, height] = gizmoSize(gizmo, image)
      const slice = gizmo.sprite.rect ? unityRectToCanvas(gizmo.sprite.rect, image.height) : { sx: 0, sy: 0, sw: image.width, sh: image.height }
      const bottom = gizmo.y - gizmo.sprite.pivot[1] * height
      const left = gizmo.x - gizmo.sprite.pivot[0] * width
      ctx.save()
      ctx.translate(px(left + width / 2), py(bottom + height / 2))
      ctx.scale(gizmo.flip_x ? -1 : 1, gizmo.flip_y ? -1 : 1)
      ctx.drawImage(image, slice.sx, slice.sy, slice.sw, slice.sh, (-width * view.zoom) / 2, (-height * view.zoom) / 2, width * view.zoom, height * view.zoom)
      ctx.restore()
      if (gizmo.node_file_id === selected) {
        ctx.strokeStyle = SELECTED
        ctx.strokeRect(px(left), py(bottom + height), width * view.zoom, height * view.zoom)
      }
    }
  }
  if (layers.colliders) {
    for (const gizmo of detail.gizmos) {
      if (gizmo.kind === 'sprite') continue
      ctx.strokeStyle = gizmo.node_file_id === selected ? SELECTED : gizmo.is_trigger ? TRIGGER : COLLIDER
      ctx.lineWidth = gizmo.node_file_id === selected ? 2.5 : 1.5
      ctx.setLineDash(gizmo.enabled ? [] : [4, 3])
      ctx.beginPath()
      if (gizmo.kind === 'circle') {
        ctx.arc(px(gizmo.x), py(gizmo.y), gizmo.radius * view.zoom, 0, Math.PI * 2)
      } else {
        const [w, h] = gizmoSize(gizmo)
        ctx.roundRect(px(gizmo.x - w / 2), py(gizmo.y + h / 2), w * view.zoom, h * view.zoom, gizmo.kind === 'capsule' ? (Math.min(w, h) * view.zoom) / 2 : 0)
      }
      ctx.stroke()
    }
    ctx.setLineDash([])
    ctx.lineWidth = 1
  }
  if (layers.pivots) {
    ctx.strokeStyle = '#ef4444'
    for (const node of detail.nodes) {
      const [x, y] = worldPosition(detail.nodes, node.file_id)
      ctx.beginPath()
      ctx.moveTo(px(x) - 4, py(y))
      ctx.lineTo(px(x) + 4, py(y))
      ctx.moveTo(px(x), py(y) - 4)
      ctx.lineTo(px(x), py(y) + 4)
      ctx.stroke()
    }
  }
}

function fitView(gizmos: PrefabGizmo2D[]): View {
  if (gizmos.length === 0) return { zoom: 64, ox: CANVAS_W / 2, oy: CANVAS_H * 0.7 }
  const xs = gizmos.flatMap((gizmo) => [gizmo.x - 1, gizmo.x + 1])
  const ys = gizmos.flatMap((gizmo) => [gizmo.y - 1, gizmo.y + 1])
  const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]
  const zoom = Math.max(4, Math.min(CANVAS_W / (maxX - minX), CANVAS_H / (maxY - minY)))
  return { zoom, ox: CANVAS_W / 2 - ((minX + maxX) / 2) * zoom, oy: CANVAS_H / 2 + ((minY + maxY) / 2) * zoom }
}

function GizmoCanvas({ detail, selected, onSelect }: { detail: PrefabDetail; selected: string | null; onSelect: (id: string) => void }) {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null)
  const [view, setView] = useState<View>(() => fitView(detail.gizmos))
  const [layers, setLayers] = useState<Layers>({ sprites: true, colliders: true, pivots: true })
  const images = useUnityImages(detail.gizmos.flatMap((gizmo) => (gizmo.sprite ? [gizmo.sprite.texture_path] : [])))
  useEffect(() => {
    const ctx = canvasRef.current?.getContext('2d')
    if (ctx) drawScene(ctx, view, detail, images, layers, selected)
  }, [view, detail, images, layers, selected])
  useEffect(() => {
    const canvas = canvasRef.current
    if (!canvas) return
    const onWheel = (event: WheelEvent) => {
      event.preventDefault()
      const box = canvas.getBoundingClientRect()
      const x = ((event.clientX - box.left) * CANVAS_W) / box.width
      const y = ((event.clientY - box.top) * CANVAS_H) / box.height
      setView((current) => {
        const zoom = Math.min(512, Math.max(2, current.zoom * (event.deltaY < 0 ? 1.15 : 1 / 1.15)))
        const ratio = zoom / current.zoom
        return { zoom, ox: x - (x - current.ox) * ratio, oy: y - (y - current.oy) * ratio }
      })
    }
    canvas.addEventListener('wheel', onWheel, { passive: false })
    return () => canvas.removeEventListener('wheel', onWheel)
  }, [])
  const toCanvas = (event: React.PointerEvent) => {
    const box = canvasRef.current?.getBoundingClientRect()
    return box ? { x: ((event.clientX - box.left) * CANVAS_W) / box.width, y: ((event.clientY - box.top) * CANVAS_H) / box.height } : { x: 0, y: 0 }
  }
  const sizeOf = (gizmo: PrefabGizmo2D): [number, number] => gizmoSize(gizmo, gizmo.sprite ? images.get(gizmo.sprite.texture_path) : undefined)
  return (
    <section className={`${CARD} flex flex-col gap-2`} aria-label="Gizmos 2D">
      <div className="flex flex-wrap items-center gap-2">
        {(['sprites', 'colliders', 'pivots'] as const).map((layer) => (
          <label key={layer} className="flex items-center gap-1 text-xs capitalize">
            <input type="checkbox" checked={layers[layer]} onChange={(event) => setLayers({ ...layers, [layer]: event.target.checked })} />
            {layer}
          </label>
        ))}
        <button type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} onClick={() => setView(fitView(detail.gizmos))}>
          Recentrer
        </button>
      </div>
      <canvas
        ref={canvasRef}
        width={CANVAS_W}
        height={CANVAS_H}
        aria-label="Canvas gizmos"
        className="w-full cursor-grab rounded border border-line bg-raised [image-rendering:pixelated]"
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId)
          drag.current = { ...toCanvas(event), moved: false }
        }}
        onPointerMove={(event) => {
          const start = drag.current
          if (!start) return
          const now = toCanvas(event)
          const [dx, dy] = [now.x - start.x, now.y - start.y]
          if (Math.abs(dx) + Math.abs(dy) > 3) start.moved = true
          if (start.moved) {
            setView((current) => ({ ...current, ox: current.ox + dx, oy: current.oy + dy }))
            drag.current = { ...now, moved: true }
          }
        }}
        onPointerUp={(event) => {
          const start = drag.current
          drag.current = null
          if (!start || start.moved) return
          const at = toCanvas(event)
          const hit = hitGizmo(detail.gizmos, (at.x - view.ox) / view.zoom, (view.oy - at.y) / view.zoom, sizeOf)
          if (hit) onSelect(hit.node_file_id)
        }}
      />
      <p className="text-xs text-ink-muted">Molette: zoom · glisser: déplacer · clic: sélectionner. Vert: collider, ambre: trigger, croix rouge: pivot.</p>
    </section>
  )
}

function Tree({ nodes, selected, onSelect }: { nodes: PrefabNode[]; selected: string | null; onSelect: (id: string) => void }) {
  const byId = useMemo(() => new Map(nodes.map((node) => [node.file_id, node])), [nodes])
  const render = (node: PrefabNode, depth: number): React.ReactNode => (
    <li key={node.file_id}>
      <button type="button" aria-current={node.file_id === selected} style={{ paddingLeft: depth * 12 + 4 }} className="flex w-full items-center gap-1 rounded py-0.5 text-left text-xs hover:bg-raised aria-[current=true]:bg-raised" onClick={() => onSelect(node.file_id)}>
        <span className={node.active ? '' : 'text-ink-faint line-through'}>{node.name || '(sans nom)'}</span>
        {node.components.some((component) => component.missing_script) ? badge('script manquant', 'text-err') : null}
      </button>
      {node.children_ids.length > 0 ? <ul>{node.children_ids.map((id) => byId.get(id)).filter((child): child is PrefabNode => child !== undefined).map((child) => render(child, depth + 1))}</ul> : null}
    </li>
  )
  const roots = nodes.filter((node) => !node.parent_file_id || !byId.has(node.parent_file_id))
  return <ul className="max-h-72 overflow-auto">{roots.map((root) => render(root, 0))}</ul>
}

interface EditApi {
  edits: Record<string, FieldEdit>
  overrides: Set<string>
  set: (fileId: string, property: string, value: string, original: string) => void
}

function FieldInput({ fileId, property, original, label, api }: { fileId: string; property: string; original: string; label: string; api: EditApi }) {
  const key = `${fileId}|${property}`
  const edit = api.edits[key]
  const tone = api.overrides.has(key) ? 'border-sky-500 text-sky-400' : edit && edit.value !== original ? 'border-amber-500' : ''
  return (
    <label className="flex items-center gap-2 text-xs">
      <span className="w-32 shrink-0 break-all text-ink-muted">{label}</span>
      <input className={`${INPUT} min-w-0 flex-1 py-0.5 ${tone}`} aria-label={`${fileId} ${property}`} value={edit?.value ?? original} onChange={(event) => api.set(fileId, property, event.target.value, original)} />
    </label>
  )
}

function ComponentFields({ fileId, field, api }: { fileId: string; field: PrefabField; api: EditApi }) {
  if (field.kind !== 'vector') return <FieldInput fileId={fileId} property={field.name} label={field.name} original={String(field.value)} api={api} />
  const vector = field.value as Record<string, number>
  return (
    <div className="flex flex-col gap-0.5">
      {AXES.filter((axis) => vector[axis] !== undefined).map((axis) => (
        <FieldInput key={axis} fileId={fileId} property={`${field.name}.${axis}`} label={`${field.name}.${axis}`} original={String(vector[axis])} api={api} />
      ))}
    </div>
  )
}

function Inspector({ detail, node, api }: { detail: PrefabDetail; node: PrefabNode; api: EditApi }) {
  const command = patchCommand(detail.path, { file_id: node.file_id, property_path: 'm_Name', value: node.name })
  return (
    <section className={`${CARD} flex flex-col gap-2`} aria-label="Inspector">
      <h2 className={H2}>{node.name}</h2>
      <FieldInput fileId={node.file_id} property="m_Name" label="m_Name" original={node.name} api={api} />
      <FieldInput fileId={node.file_id} property="m_IsActive" label="m_IsActive" original={node.active ? '1' : '0'} api={api} />
      <FieldInput fileId={node.file_id} property="m_TagString" label="m_TagString" original={node.tag} api={api} />
      <FieldInput fileId={node.file_id} property="m_Layer" label="m_Layer" original={String(node.layer)} api={api} />
      <AgentRefActions reference={{ path: detail.path, guid: detail.guid, detail: `GameObject ${node.name}, fileID ${node.file_id}`, command }} />
      {node.components.map((component) => (
        <div key={component.file_id} className="flex flex-col gap-1 border-t border-line pt-2">
          <p className="flex flex-wrap items-center gap-1 text-xs font-semibold">
            {component.type_name} <span className="font-mono font-normal text-ink-faint">&amp;{component.file_id}</span>
            {component.missing_script ? badge('script manquant', 'text-err') : null}
          </p>
          {component.script_path ? <p className="break-all font-mono text-[11px] text-ink-muted">{component.script_path}</p> : null}
          {component.fields.map((field) => (
            <ComponentFields key={field.name} fileId={component.file_id} field={field} api={api} />
          ))}
          <AgentRefActions
            reference={{ path: detail.path, guid: detail.guid, detail: `${component.type_name} fileID ${component.file_id} sur ${node.name}`, command: patchCommand(detail.path, { file_id: component.file_id, property_path: component.fields[0]?.name ?? 'm_Enabled', value: '' }) }}
          />
        </div>
      ))}
    </section>
  )
}

function PrefabView({ detail }: { detail: PrefabDetail }) {
  const [selected, setSelected] = useState<string | null>(detail.nodes[0]?.file_id ?? null)
  const [edits, setEdits] = useState<Record<string, FieldEdit>>({})
  const [diff, setDiff] = useState<string | null>(null)
  const patch = usePatchPrefab()
  const overrides = useMemo(() => new Set(detail.overrides.map((item) => `${item.target_file_id}|${item.property_path}`)), [detail.overrides])
  const api: EditApi = { edits, overrides, set: (fileId, property, value, original) => setEdits((current) => ({ ...current, [`${fileId}|${property}`]: { fileId, property, value, original } })) }
  const patches = buildPatches(edits)
  const node = detail.nodes.find((item) => item.file_id === selected) ?? null
  const run = (dryRun: boolean) =>
    patch.mutate(
      { path: detail.path, patches, dryRun },
      {
        onSuccess: (result) => {
          setDiff(result.diff)
          if (!dryRun) setEdits({})
        },
      },
    )
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className={H2}>{detail.root_name}</h2>
        {detail.is_variant ? badge('Variant', 'text-sky-400') : null}
        {detail.source_prefab_path ? <span className="break-all font-mono text-xs text-ink-muted">← {detail.source_prefab_path}</span> : null}
        <AgentRefActions reference={{ path: detail.path, guid: detail.guid, detail: `${detail.nodes.length} GameObject(s), ${detail.overrides.length} override(s), ${detail.missing_script_count} script(s) manquant(s)`, command: `aidp unity prefab --project . --path ${detail.path}` }} />
      </div>
      <div className="grid gap-3 @5xl:grid-cols-[2fr_1fr]">
        <div className="flex flex-col gap-3">
          <GizmoCanvas detail={detail} selected={selected} onSelect={setSelected} />
          <section className={CARD} aria-label="Hiérarchie">
            <h2 className={H2}>Hiérarchie</h2>
            <Tree nodes={detail.nodes} selected={selected} onSelect={setSelected} />
          </section>
          {detail.overrides.length > 0 ? (
            <section className={CARD} aria-label="Overrides">
              <h2 className={H2}>Overrides ({detail.overrides.length})</h2>
              <div className="flex max-h-72 flex-col gap-1 overflow-auto">
                {detail.overrides.map((item, index) => (
                  <FieldInput key={`${item.target_file_id}:${item.property_path}:${index}`} fileId={item.prefab_instance_id} property={`${item.target_file_id}:${item.property_path}`} label={item.property_path} original={item.value} api={{ ...api, overrides: new Set(detail.overrides.map((o) => `${o.prefab_instance_id}|${o.target_file_id}:${o.property_path}`)) }} />
                ))}
              </div>
            </section>
          ) : null}
        </div>
        <div className="flex flex-col gap-3">
          {node ? <Inspector detail={detail} node={node} api={api} /> : <p className="text-sm text-ink-muted">Sélectionne un GameObject.</p>}
          <section className={`${CARD} flex flex-col gap-2`} aria-label="Patch">
            <h2 className={H2}>Patch ({patches.length})</h2>
            <div className="flex gap-2">
              <button type="button" className={BUTTON} disabled={patches.length === 0 || patch.isPending} onClick={() => run(true)}>
                Prévisualiser diff
              </button>
              <button type="button" className={BUTTON_PRIMARY} disabled={patches.length === 0 || patch.isPending} onClick={() => run(false)}>
                Appliquer patch
              </button>
            </div>
            {patch.isError ? <p role="alert" className="text-xs text-err">{patch.error.message}</p> : null}
            {diff !== null ? (
              <pre className="max-h-64 overflow-auto rounded bg-raised p-2 font-mono text-[11px]" aria-label="Diff">
                {diffLines(diff).map((line, index) => (
                  <span key={index} className={`block ${line.kind === 'add' ? 'text-ok' : line.kind === 'del' ? 'text-err' : 'text-ink-muted'}`}>
                    {line.text}
                  </span>
                ))}
              </pre>
            ) : null}
          </section>
        </div>
      </div>
    </div>
  )
}

function PrefabList({ prefabs, selected, onSelect }: { prefabs: PrefabSummary[]; selected: string | null; onSelect: (path: string) => void }) {
  const [search, setSearch] = useState('')
  const shown = useMemo(() => {
    const needle = search.trim().toLowerCase()
    return prefabs.filter((prefab) => !needle || prefab.path.toLowerCase().includes(needle) || prefab.root_name.toLowerCase().includes(needle))
  }, [prefabs, search])
  return (
    <section className={CARD} aria-label="Prefabs">
      <h2 className={H2}>Prefabs ({shown.length})</h2>
      <input className={`${INPUT} mb-2 w-full`} aria-label="Recherche" placeholder="Rechercher un prefab" value={search} onChange={(event) => setSearch(event.target.value)} />
      <ul className="flex max-h-[36rem] flex-col gap-1 overflow-auto">
        {shown.map((prefab) => (
          <li key={prefab.path}>
            <button type="button" aria-current={prefab.path === selected} className="w-full rounded px-1 py-1 text-left hover:bg-raised aria-[current=true]:bg-raised" onClick={() => onSelect(prefab.path)}>
              <span className="block break-all font-mono text-xs">{prefab.path}</span>
              <span className="flex flex-wrap gap-1">
                {prefab.is_variant ? badge('Variant', 'text-sky-400') : null}
                {prefab.missing_script_count > 0 ? badge(`Missing Script ${prefab.missing_script_count}`, 'text-err') : null}
                {badge(`${prefab.component_count} comp.`, 'text-ink-muted')}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  )
}

/** One prefab: canvas, hierarchy, inspector, overrides and patch (also a chat card). */
export function UnityPrefabDetail({ path }: { path: string }) {
  const query = useUnityPrefab(path)
  return (
    <Async query={query} what="Prefab Unity">
      {(detail) => <PrefabView key={detail.path} detail={detail} />}
    </Async>
  )
}

export function UnityPrefabsTab({ initial = null }: { initial?: string | null }) {
  const query = useUnityPrefabs()
  const [selected, setSelected] = useState<string | null>(initial)
  return (
    <Async query={query} what="Prefabs du projet Unity">
      {(prefabs) => (
        <div className="grid gap-4 @3xl:grid-cols-[1fr_3fr]">
          <PrefabList prefabs={prefabs} selected={selected} onSelect={setSelected} />
          {selected ? <UnityPrefabDetail path={selected} /> : <p className="text-sm text-ink-muted">Choisis un prefab.</p>}
        </div>
      )}
    </Async>
  )
}
