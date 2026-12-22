import type { AnimatorCondition, AnimatorLayer, AnimatorParam, AnimatorTransition } from './inspectTypes'

export type SimValue = boolean | number
export type SimValues = Record<string, SimValue>

const MAX_HOPS = 16
const NODE_W = 140
const NODE_H = 36

export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

export interface Fit {
  scale: number
  ox: number
  oy: number
}

/** Parameter values at rest: the defaults of the controller, triggers off. */
export function initialValues(params: AnimatorParam[]): SimValues {
  const values: SimValues = {}
  for (const p of params) {
    values[p.name] = p.kind === 'float' ? p.default_float : p.kind === 'int' ? p.default_int : p.kind === 'bool' ? p.default_bool : false
  }
  return values
}

/** Whether one transition condition holds for the current parameter values. */
export function conditionHolds(condition: AnimatorCondition, value: SimValue | undefined): boolean {
  if (value === undefined) return false
  const n = Number(value)
  switch (condition.mode) {
    case 'if':
      return Boolean(value)
    case 'if_not':
      return !value
    case 'greater':
      return n > condition.threshold
    case 'less':
      return n < condition.threshold
    case 'equals':
      return n === condition.threshold
    case 'not_equals':
      return n !== condition.threshold
    default:
      return false
  }
}

function fires(t: AnimatorTransition, values: SimValues, current: string, elapsed: boolean): boolean {
  if (t.is_exit || t.dst_state === null || t.dst_state === current) return false
  if (t.conditions.length === 0) return elapsed && t.has_exit_time
  return t.conditions.every((c) => conditionHolds(c, values[c.parameter]))
}

export interface SimStep {
  state: string
  values: SimValues
  transition: AnimatorTransition | null
}

/** One move: AnyState transitions first, then those of the current state; fired triggers are consumed. */
export function evaluateAnimatorStep(layer: AnimatorLayer, params: AnimatorParam[], values: SimValues, current: string, elapsed = false): SimStep {
  const state = layer.states.find((s) => s.file_id === current)
  const candidates = [...layer.any_state_transitions, ...(state?.transitions ?? [])]
  const hit = candidates.find((t) => fires(t, values, current, elapsed))
  if (!hit || hit.dst_state === null) return { state: current, values, transition: null }
  const next: SimValues = { ...values }
  for (const c of hit.conditions) {
    if (params.find((p) => p.name === c.parameter)?.kind === 'trigger') next[c.parameter] = false
  }
  return { state: hit.dst_state, values: next, transition: hit }
}

/** Steps until no transition fires (at most 16 hops, never twice through a state): the states walked. */
export function settle(layer: AnimatorLayer, params: AnimatorParam[], values: SimValues, current: string, elapsed = false): { state: string; values: SimValues; walked: string[] } {
  const walked: string[] = []
  const seen = new Set([current])
  let step: SimStep = { state: current, values, transition: null }
  for (let hop = 0; hop < MAX_HOPS; hop += 1) {
    step = evaluateAnimatorStep(layer, params, step.values, step.state, elapsed && hop === 0)
    if (!step.transition || seen.has(step.state)) break
    seen.add(step.state)
    walked.push(step.state)
  }
  return { state: walked.length > 0 ? (walked[walked.length - 1] as string) : current, values: step.values, walked }
}

/** Scale and offset that centre `rects` in a `width` x `height` viewport with `pad` around. */
export function fitBounds(rects: Rect[], width: number, height: number, pad = 16): Fit {
  if (rects.length === 0) return { scale: 1, ox: 0, oy: 0 }
  const minX = Math.min(...rects.map((r) => r.x))
  const minY = Math.min(...rects.map((r) => r.y))
  const maxX = Math.max(...rects.map((r) => r.x + r.w))
  const maxY = Math.max(...rects.map((r) => r.y + r.h))
  const spanX = Math.max(maxX - minX, 1)
  const spanY = Math.max(maxY - minY, 1)
  const scale = Math.min((width - 2 * pad) / spanX, (height - 2 * pad) / spanY)
  return { scale, ox: (width - spanX * scale) / 2 - minX * scale, oy: (height - spanY * scale) / 2 - minY * scale }
}

/** Node rectangles of a layer in controller coordinates, the `AnyState` node included under id `any`. */
export function graphRects(layer: AnimatorLayer): Map<string, Rect> {
  const rects = new Map<string, Rect>()
  for (const s of layer.states) rects.set(s.file_id, { x: s.x, y: s.y, w: NODE_W, h: NODE_H })
  const minX = Math.min(0, ...layer.states.map((s) => s.x))
  const minY = Math.min(0, ...layer.states.map((s) => s.y))
  rects.set('any', { x: minX - NODE_W - 60, y: minY, w: NODE_W, h: NODE_H })
  return rects
}

const OPS = { greater: '>', less: '<', equals: '==', not_equals: '!=' } as const

/** `moving`, `!moving`, `speed > 3`. */
export function conditionLabel(c: AnimatorCondition): string {
  if (c.mode === 'if') return c.parameter
  if (c.mode === 'if_not') return `!${c.parameter}`
  const op = c.mode === 'unknown' ? undefined : OPS[c.mode]
  return op ? `${c.parameter} ${op} ${c.threshold}` : `${c.parameter} ?`
}

/** Where the segment from the centre of `rect` toward `target` leaves `rect`. */
export function borderPoint(rect: Rect, target: { x: number; y: number }): { x: number; y: number } {
  const cx = rect.x + rect.w / 2
  const cy = rect.y + rect.h / 2
  const dx = target.x - cx
  const dy = target.y - cy
  if (dx === 0 && dy === 0) return { x: cx, y: cy }
  const t = Math.min(dx === 0 ? Infinity : rect.w / 2 / Math.abs(dx), dy === 0 ? Infinity : rect.h / 2 / Math.abs(dy))
  return { x: cx + dx * t, y: cy + dy * t }
}
