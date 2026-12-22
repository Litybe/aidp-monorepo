import { borderPoint, conditionHolds, conditionLabel, evaluateAnimatorStep, fitBounds, graphRects, initialValues, settle } from './animatorSim'
import type { AnimatorLayer, AnimatorParam, AnimatorTransition } from './inspectTypes'

const PARAMS: AnimatorParam[] = [
  { name: 'moving', kind: 'bool', default_float: 0, default_int: 0, default_bool: false },
  { name: 'speed', kind: 'float', default_float: 1.5, default_int: 0, default_bool: false },
  { name: 'hit', kind: 'trigger', default_float: 0, default_int: 0, default_bool: false },
]

const t = (id: string, src: string | null, dst: string, conditions: AnimatorTransition['conditions'], exit = false): AnimatorTransition => ({
  file_id: id,
  src_state: src,
  dst_state: dst,
  is_exit: false,
  has_exit_time: exit,
  exit_time: 0.75,
  duration: 0.1,
  conditions,
})

const state = (id: string, x: number, y: number, transitions: AnimatorTransition[]) => ({
  file_id: id,
  name: id,
  speed: 1,
  x,
  y,
  motion_path: null,
  motion_guid: null,
  is_default: id === 'idle',
  is_orphan: false,
  missing_motion: false,
  transitions,
})

const LAYER: AnimatorLayer = {
  name: 'Base',
  default_state: 'idle',
  states: [
    state('idle', 200, 0, [t('1', 'idle', 'run', [{ parameter: 'moving', mode: 'if', threshold: 0 }])]),
    state('run', 400, 0, [t('2', 'run', 'idle', [{ parameter: 'moving', mode: 'if_not', threshold: 0 }]), t('3', 'run', 'dash', [{ parameter: 'speed', mode: 'greater', threshold: 3 }])]),
    state('dash', 400, 100, [t('4', 'dash', 'idle', [], true)]),
    state('hurt', 0, 100, []),
  ],
  any_state_transitions: [t('9', null, 'hurt', [{ parameter: 'hit', mode: 'if', threshold: 0 }])],
}

describe('animator simulator', () => {
  it('starts from the controller defaults', () => {
    expect(initialValues(PARAMS)).toEqual({ moving: false, speed: 1.5, hit: false })
  })

  it('evaluates every condition mode', () => {
    const c = (mode: 'if' | 'if_not' | 'greater' | 'less' | 'equals' | 'not_equals', threshold = 2) => ({ parameter: 'p', mode, threshold })
    expect(conditionHolds(c('if'), true)).toBe(true)
    expect(conditionHolds(c('if_not'), true)).toBe(false)
    expect(conditionHolds(c('greater'), 3)).toBe(true)
    expect(conditionHolds(c('less'), 3)).toBe(false)
    expect(conditionHolds(c('equals'), 2)).toBe(true)
    expect(conditionHolds(c('not_equals'), 2)).toBe(false)
    expect(conditionHolds(c('if'), undefined)).toBe(false)
  })

  it('moves along a bool condition and back', () => {
    const run = evaluateAnimatorStep(LAYER, PARAMS, { moving: true, speed: 1, hit: false }, 'idle')
    expect(run.state).toBe('run')
    expect(evaluateAnimatorStep(LAYER, PARAMS, { moving: false, speed: 1, hit: false }, 'run').state).toBe('idle')
    expect(evaluateAnimatorStep(LAYER, PARAMS, { moving: false, speed: 1, hit: false }, 'idle').transition).toBeNull()
  })

  it('fires AnyState triggers and consumes them', () => {
    const step = evaluateAnimatorStep(LAYER, PARAMS, { moving: false, speed: 1, hit: true }, 'run')
    expect(step.state).toBe('hurt')
    expect(step.values['hit']).toBe(false)
  })

  it('only takes an exit-time transition once the clip ended', () => {
    const values = { moving: false, speed: 1, hit: false }
    expect(evaluateAnimatorStep(LAYER, PARAMS, values, 'dash').transition).toBeNull()
    expect(evaluateAnimatorStep(LAYER, PARAMS, values, 'dash', true).state).toBe('idle')
  })

  it('settles through chained transitions without looping forever', () => {
    const result = settle(LAYER, PARAMS, { moving: true, speed: 5, hit: false }, 'idle')
    expect(result.walked).toEqual(['run', 'dash'])
    expect(result.state).toBe('dash')
    expect(settle(LAYER, PARAMS, { moving: false, speed: 1, hit: false }, 'idle').walked).toEqual([])
  })

  it('labels conditions', () => {
    expect(conditionLabel({ parameter: 'speed', mode: 'greater', threshold: 3 })).toBe('speed > 3')
    expect(conditionLabel({ parameter: 'moving', mode: 'if_not', threshold: 0 })).toBe('!moving')
    expect(conditionLabel({ parameter: 'moving', mode: 'if', threshold: 0 })).toBe('moving')
  })
})

describe('graph framing', () => {
  it('fits and centres rectangles in the viewport', () => {
    const fit = fitBounds([{ x: 0, y: 0, w: 100, h: 50 }, { x: 300, y: 100, w: 100, h: 50 }], 440, 220, 20)
    expect(fit.scale).toBe(1)
    expect(fit.ox).toBe(20)
    expect(fit.oy).toBe(35)
    expect(fitBounds([], 100, 100)).toEqual({ scale: 1, ox: 0, oy: 0 })
  })

  it('clips an edge at the border of the node', () => {
    const rect = { x: 0, y: 0, w: 100, h: 40 }
    expect(borderPoint(rect, { x: 300, y: 20 })).toEqual({ x: 100, y: 20 })
    expect(borderPoint(rect, { x: 50, y: 200 })).toEqual({ x: 50, y: 40 })
    expect(borderPoint(rect, { x: 50, y: 20 })).toEqual({ x: 50, y: 20 })
  })

  it('places AnyState left of every state', () => {
    const rects = graphRects(LAYER)
    expect(rects.get('any')!.x + rects.get('any')!.w).toBeLessThan(0)
    expect(rects.get('run')).toMatchObject({ x: 400, y: 0 })
  })
})
