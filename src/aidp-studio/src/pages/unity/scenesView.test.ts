import { layerUsage, lightBudget, mapFit } from './scenesView'
import type { ScenesReport } from './inspectTypes'

const REPORT: ScenesReport = {
  tag_manager: { tags: [], layers: [], rendering_layers: [], sorting_layers: [{ name: 'Default', unique_id: '0', locked: false }, { name: 'Props', unique_id: '7', locked: false }, { name: 'Unused', unique_id: '9', locked: false }] },
  scenes: [
    { path: 'Assets/A.unity', guid: 'a', size_bytes: 1, game_object_count: 1, sprite_renderer_count: 3, tilemap_count: 0, light2d_count: 0, missing_script_count: 0, sorting_layer_usage: { Default: 2, Props: 1 } },
    { path: 'Assets/B.unity', guid: 'b', size_bytes: 1, game_object_count: 1, sprite_renderer_count: 2, tilemap_count: 0, light2d_count: 0, missing_script_count: 0, sorting_layer_usage: { Default: 1, '#42': 1 } },
  ],
  ldtk_maps: [],
}

describe('scenes view helpers', () => {
  it('colours the Light2D budget', () => {
    expect([0, 4, 5, 8, 9].map(lightBudget)).toEqual(['ok', 'ok', 'warn', 'warn', 'err'])
  })

  it('accumulates usage per layer in TagManager order, undeclared layers last', () => {
    expect(layerUsage(REPORT).map((l) => [l.name, l.total])).toEqual([['Default', 3], ['Props', 1], ['Unused', 0], ['#42', 1]])
    expect(layerUsage(REPORT)[3]?.unique_id).toBeNull()
  })

  it('fits LDtk levels at their world coordinates', () => {
    const level = (uid: number, x: number, y: number, w: number, h: number) => ({ identifier: `R${uid}`, uid, world_x: x, world_y: y, px_wid: w, px_hei: h, bg_color: null, neighbours: [], entity_count: 0, light_entity_count: 0 })
    const fit = mapFit([level(1, 0, 0, 100, 100), level(2, 100, 0, 100, 100)], 224, 124)
    expect(fit.scale).toBe(1)
    expect(fit.ox).toBe(12)
    expect(fit.oy).toBe(12)
  })
})
