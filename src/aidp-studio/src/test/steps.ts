import type { StepState } from '../api/types/flows'

/** A step as the daemon sends it: every field is present, `null` or empty when it has no value. */
export function stepState(step: Partial<StepState>): StepState {
  return { status: 'pending', reason: null, detail: null, outputs: {}, iteration: 0, warnings: [], started_at: null, finished_at: null, phase: null, ...step }
}
