import { fitBounds } from './animatorSim'
import type { Fit, Rect } from './animatorSim'
import type { LdtkLevel, ScenesReport } from './inspectTypes'

export type Budget = 'ok' | 'warn' | 'err'

const LIGHT_WARN = 4
const LIGHT_MAX = 8

/** Light2D budget of a scene: green up to 4, amber up to 8, red above. */
export function lightBudget(count: number): Budget {
  if (count > LIGHT_MAX) return 'err'
  return count > LIGHT_WARN ? 'warn' : 'ok'
}

export interface LayerUsage {
  name: string
  unique_id: string | null
  total: number
}

/** TagManager order first, then layers a scene uses that the TagManager does not declare. */
export function layerUsage(report: ScenesReport): LayerUsage[] {
  const totals = new Map<string, number>()
  for (const scene of report.scenes) {
    for (const [name, count] of Object.entries(scene.sorting_layer_usage)) totals.set(name, (totals.get(name) ?? 0) + count)
  }
  const declared = report.tag_manager.sorting_layers.map((l) => ({ name: l.name, unique_id: l.unique_id, total: totals.get(l.name) ?? 0 }))
  const known = new Set(declared.map((l) => l.name))
  const extra = [...totals.entries()].filter(([name]) => !known.has(name)).map(([name, total]) => ({ name, unique_id: null, total }))
  return [...declared, ...extra]
}

export function levelRect(level: LdtkLevel): Rect {
  return { x: level.world_x, y: level.world_y, w: level.px_wid, h: level.px_hei }
}

/** Fit of every level of a map in a `width` x `height` viewport. */
export function mapFit(levels: LdtkLevel[], width: number, height: number): Fit {
  return fitBounds(levels.map(levelRect), width, height, 12)
}
