/** Result file of the playtest TestGate bridge (`<id>-<mode>.json`). */
export interface TestRunResult {
  total?: number
  passed?: number
  failed?: number
  skipped?: number
  error?: string | null
  failures?: { name: string; message?: string | null }[]
}

export interface TestRunReply {
  pending: boolean
  result?: TestRunResult
}

export type TestMode = 'EditMode' | 'PlayMode'

/** One line for the card: `12/12 réussis`, `2 échecs sur 12`, `aucun test trouvé`, or the bridge error. */
export function testRunSummary(result: TestRunResult): { text: string; tone: 'ok' | 'danger' | 'muted' } {
  if (result.error) return { text: result.error, tone: 'danger' }
  const total = result.total ?? 0
  if (total === 0) return { text: 'aucun test trouvé', tone: 'muted' }
  const failed = result.failed ?? 0
  if (failed > 0) return { text: `${failed} échec${failed > 1 ? 's' : ''} sur ${total}`, tone: 'danger' }
  return { text: `${result.passed ?? total}/${total} réussis`, tone: 'ok' }
}
