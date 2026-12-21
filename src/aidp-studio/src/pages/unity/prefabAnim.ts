import type { AnimFloatCurve, AnimFrame, PrefabFieldPatch, PrefabGizmo2D, PrefabNode, SliceRect } from './inspectTypes'

/** Unity slices are bottom-left based; a canvas is top-left: `sy = imageHeight - y - height`. */
export function unityRectToCanvas(rect: SliceRect, imageHeight: number): { sx: number; sy: number; sw: number; sh: number } {
  return { sx: rect.x, sy: imageHeight - rect.y - rect.height, sw: rect.width, sh: rect.height }
}

/** Position of a node in the prefab, parent scales applied (rotation ignored, as the 2D gizmos are). */
export function worldPosition(nodes: PrefabNode[], id: string): [number, number] {
  const byId = new Map(nodes.map((node) => [node.file_id, node]))
  const chain: PrefabNode[] = []
  for (let node = byId.get(id); node && chain.length < 64; node = node.parent_file_id ? byId.get(node.parent_file_id) : undefined) chain.push(node)
  let position: [number, number] = [0, 0]
  let scale: [number, number] = [1, 1]
  for (const node of chain.reverse()) {
    position = [position[0] + scale[0] * node.local_position[0], position[1] + scale[1] * node.local_position[1]]
    scale = [scale[0] * node.local_scale[0], scale[1] * node.local_scale[1]]
  }
  return position
}

/** Size in world units; a sprite without slice takes the size of its image. */
export function gizmoSize(gizmo: PrefabGizmo2D, image?: { width: number; height: number }): [number, number] {
  if (gizmo.kind === 'circle') return [gizmo.radius * 2, gizmo.radius * 2]
  if (gizmo.kind !== 'sprite') return [gizmo.width, gizmo.height]
  const sprite = gizmo.sprite
  const source = sprite?.rect ?? image
  if (!sprite || !source) return [0, 0]
  return [(source.width / sprite.pixels_per_unit) * Math.abs(gizmo.scale[0]), (source.height / sprite.pixels_per_unit) * Math.abs(gizmo.scale[1])]
}

/** The topmost enabled gizmo under the world point `(wx, wy)`, colliders before sprites. */
export function hitGizmo(gizmos: PrefabGizmo2D[], wx: number, wy: number, sizeOf: (gizmo: PrefabGizmo2D) => [number, number] = gizmoSize): PrefabGizmo2D | null {
  const hits = gizmos.filter((gizmo) => {
    const [width, height] = sizeOf(gizmo)
    const pivot = gizmo.sprite?.pivot ?? [0.5, 0.5]
    const left = gizmo.kind === 'sprite' ? gizmo.x - pivot[0] * width : gizmo.x - width / 2
    const bottom = gizmo.kind === 'sprite' ? gizmo.y - pivot[1] * height : gizmo.y - height / 2
    return wx >= left && wx <= left + width && wy >= bottom && wy <= bottom + height
  })
  const rank = (gizmo: PrefabGizmo2D) => (gizmo.kind === 'sprite' ? gizmo.sorting_order : 1000)
  return hits.sort((a, b) => rank(b) - rank(a))[0] ?? null
}

export interface FieldEdit {
  fileId: string
  property: string
  value: string
  original: string
}

/** Only the edits whose value differs from the original, in the shape of `POST /unity/prefab/patch`. */
export function buildPatches(edits: Record<string, FieldEdit>): PrefabFieldPatch[] {
  return Object.values(edits)
    .filter((edit) => edit.value.trim() !== edit.original.trim())
    .map((edit) => ({ file_id: edit.fileId, property_path: edit.property, value: edit.value }))
}

/** The `aidp unity prefab-patch` command that reproduces one edit. */
export function patchCommand(path: string, patch: PrefabFieldPatch, dryRun = true): string {
  const quoted = `"${patch.value.replace(/(["\\$`])/g, '\\$1')}"`
  return `aidp unity prefab-patch --project . --path ${path} --file-id ${patch.file_id} --property ${patch.property_path} --value ${quoted}${dryRun ? ' --dry-run' : ''}`
}

export type DiffLineKind = 'add' | 'del' | 'hunk' | 'meta'

/** The lines of a unified diff, tagged for colouring. */
export function diffLines(diff: string): { kind: DiffLineKind; text: string }[] {
  return diff
    .split('\n')
    .filter((line) => line !== '')
    .map((text) => {
      if (text.startsWith('+++') || text.startsWith('---')) return { kind: 'meta', text }
      if (text.startsWith('@@')) return { kind: 'hunk', text }
      return { kind: text.startsWith('+') ? 'add' : text.startsWith('-') ? 'del' : 'meta', text }
    })
}

/** Index of the frame shown at `time` (the last one starting at or before it). */
export function frameAt(frames: Pick<AnimFrame, 'time'>[], time: number): number {
  let found = 0
  frames.forEach((frame, index) => {
    if (frame.time <= time + 1e-9) found = index
  })
  return found
}

/** Neighbour of frame `index`, wrapping when `loop`; `null` at the ends of a one-shot clip. */
export function neighbourFrame(index: number, count: number, step: -1 | 1, loop: boolean): number | null {
  const next = index + step
  if (next >= 0 && next < count) return next
  return loop && count > 1 ? (next + count) % count : null
}

/** Playback time after `deltaSec` at `speed`, and whether the clip ended. */
export function advanceTime(time: number, deltaSec: number, speed: number, duration: number, loop: boolean): { time: number; ended: boolean } {
  const next = time + deltaSec * speed
  if (duration <= 0) return { time: 0, ended: true }
  if (next < duration) return { time: next, ended: false }
  return loop ? { time: next % duration, ended: false } : { time: duration, ended: true }
}

/** Linear value of a curve at `time`, clamped to its first and last key. */
export function curveValueAt(keys: [number, number][], time: number): number | null {
  const first = keys[0]
  if (!first) return null
  if (time <= first[0]) return first[1]
  for (let i = 1; i < keys.length; i++) {
    const [t1, v1] = keys[i] as [number, number]
    const [t0, v0] = keys[i - 1] as [number, number]
    if (time <= t1) return t1 === t0 ? v1 : v0 + ((v1 - v0) * (time - t0)) / (t1 - t0)
  }
  return (keys[keys.length - 1] as [number, number])[1]
}

export interface ColliderBox {
  path: string
  offset: [number, number]
  size: [number, number]
  enabled: boolean
}

/** The animated hitboxes at `time`: one box per curve path, from its `m_Offset`, `m_Size` and `m_Enabled` curves. */
export function colliderBoxesAt(curves: AnimFloatCurve[], time: number): ColliderBox[] {
  const boxes = new Map<string, ColliderBox>()
  for (const curve of curves) {
    const value = curveValueAt(curve.keys, time)
    if (value === null) continue
    const box = boxes.get(curve.path) ?? { path: curve.path, offset: [0, 0], size: [0, 0], enabled: true }
    boxes.set(curve.path, box)
    if (curve.attribute === 'm_Offset.x') box.offset[0] = value
    else if (curve.attribute === 'm_Offset.y') box.offset[1] = value
    else if (curve.attribute === 'm_Size.x') box.size[0] = value
    else if (curve.attribute === 'm_Size.y') box.size[1] = value
    else if (curve.attribute === 'm_Enabled' || curve.attribute === 'm_IsActive') box.enabled = value >= 0.5
  }
  return [...boxes.values()].filter((box) => box.size[0] > 0 && box.size[1] > 0)
}
