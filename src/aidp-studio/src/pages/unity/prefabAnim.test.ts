import { describe, expect, it } from 'vitest'
import type { PrefabGizmo2D, PrefabNode } from './inspectTypes'
import { advanceTime, buildPatches, colliderBoxesAt, curveValueAt, diffLines, frameAt, gizmoSize, hitGizmo, neighbourFrame, patchCommand, unityRectToCanvas, worldPosition } from './prefabAnim'

const node = (file_id: string, parent: string | null, position: [number, number], scale: [number, number] = [1, 1]): PrefabNode => ({
  file_id,
  transform_file_id: null,
  parent_file_id: parent,
  children_ids: [],
  name: file_id,
  active: true,
  tag: '',
  layer: 0,
  local_position: [position[0], position[1], 0],
  local_scale: [scale[0], scale[1], 1],
  components: [],
})

const box = (over: Partial<PrefabGizmo2D>): PrefabGizmo2D => ({
  node_file_id: 'a',
  component_file_id: 'b',
  kind: 'box',
  x: 0,
  y: 0,
  width: 2,
  height: 2,
  radius: 0,
  vertical: true,
  is_trigger: false,
  enabled: true,
  scale: [1, 1],
  sorting_order: 0,
  flip_x: false,
  flip_y: false,
  sprite: null,
  ...over,
})

describe('prefab and anim helpers', () => {
  it('flips the Unity slice rect to the canvas', () => {
    expect(unityRectToCanvas({ x: 16, y: 8, width: 16, height: 24 }, 64)).toEqual({ sx: 16, sy: 32, sw: 16, sh: 24 })
  })

  it('accumulates parent position and scale', () => {
    const nodes = [node('r', null, [1, 2], [2, 2]), node('c', 'r', [1, 0])]
    expect(worldPosition(nodes, 'c')).toEqual([3, 2])
  })

  it('sizes sprites from the slice and picks colliders over sprites', () => {
    const sprite = box({ kind: 'sprite', scale: [2, 1], sprite: { guid: 'g', file_id: '1', texture_path: 'p', sprite_name: null, rect: { x: 0, y: 0, width: 16, height: 32 }, pivot: [0.5, 0.5], pixels_per_unit: 16 } })
    expect(gizmoSize(sprite)).toEqual([2, 2])
    expect(hitGizmo([sprite, box({ component_file_id: 'c' })], 0.5, 0.5)?.component_file_id).toBe('c')
    expect(hitGizmo([box({})], 5, 5)).toBeNull()
  })

  it('keeps only changed edits and formats the agent command', () => {
    const patches = buildPatches({
      a: { fileId: '10', property: 'm_Name', value: 'Zed', original: 'Hero' },
      b: { fileId: '11', property: 'm_Size.x', value: '2', original: '2 ' },
    })
    expect(patches).toEqual([{ file_id: '10', property_path: 'm_Name', value: 'Zed' }])
    expect(patchCommand('Assets/a.prefab', patches[0]!)).toBe('aidp unity prefab-patch --project . --path Assets/a.prefab --file-id 10 --property m_Name --value "Zed" --dry-run')
  })

  it('tags diff lines', () => {
    const kinds = diffLines('--- a/x\n+++ b/x\n@@ -1,1 +1,1 @@ !u!1 &1\n-  a: 1\n+  a: 2\n').map((line) => line.kind)
    expect(kinds).toEqual(['meta', 'meta', 'hunk', 'del', 'add'])
  })

  it('finds, steps and advances frames', () => {
    const frames = [{ time: 0 }, { time: 0.1 }, { time: 0.3 }]
    expect(frameAt(frames, 0.2)).toBe(1)
    expect(neighbourFrame(2, 3, 1, true)).toBe(0)
    expect(neighbourFrame(2, 3, 1, false)).toBeNull()
    expect(neighbourFrame(0, 3, -1, true)).toBe(2)
    expect(advanceTime(0.25, 0.1, 1, 0.3, true).time).toBeCloseTo(0.05)
    expect(advanceTime(0.25, 0.1, 1, 0.3, false)).toEqual({ time: 0.3, ended: true })
  })

  it('interpolates collider curves into boxes', () => {
    expect(curveValueAt([[0, 0], [1, 2]], 0.5)).toBe(1)
    const boxes = colliderBoxesAt(
      [
        { path: 'Hit', attribute: 'm_Offset.x', class_id: 61, keys: [[0, 0], [1, 2]] },
        { path: 'Hit', attribute: 'm_Size.x', class_id: 61, keys: [[0, 1]] },
        { path: 'Hit', attribute: 'm_Size.y', class_id: 61, keys: [[0, 3]] },
      ],
      0.5,
    )
    expect(boxes).toEqual([{ path: 'Hit', offset: [1, 0], size: [1, 3], enabled: true }])
  })
})
