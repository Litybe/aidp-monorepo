import { showToast } from '../lib/toast'
import { recordUndo } from '../lib/undo'
import { apiPost } from './http'
import { routes } from './actions'

const toggle = (flowKey: string, pause: boolean) => apiPost(pause ? routes.flowPause(flowKey) : routes.flowResume(flowKey))

/** Call once a pause (true) or a resume (false) of a flow has succeeded: makes it undoable. */
export function recordFlowToggle(flowKey: string, paused: boolean): void {
  recordUndo({
    label: `${paused ? 'pause' : 'reprise'} du flow ${flowKey}`,
    undo: () => toggle(flowKey, !paused),
    redo: () => toggle(flowKey, paused),
  })
}

/** Pause or resume from outside a button (context menu), then record it. */
export async function toggleFlow(flowKey: string, pause: boolean): Promise<void> {
  try {
    await toggle(flowKey, pause) // the cache refresh is done by `apiPost`'s action listener
  } catch (error) {
    showToast(`${pause ? 'Pause' : 'Reprise'} impossible : ${error instanceof Error ? error.message : String(error)}`)
    return
  }
  recordFlowToggle(flowKey, pause)
}
