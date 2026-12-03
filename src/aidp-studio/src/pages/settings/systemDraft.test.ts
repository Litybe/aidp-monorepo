import { diffBody, fieldIssues, fieldKind, fieldRange, mergeRefresh, putBody, rangeText, setAt, touchedPaths } from './systemDraft'

const BASE = {
  gateway: { max_live_sessions: 32, max_open_streams: 64 },
  memory: { hook_k: 12, mmr_lambda: 1, source_weights: { code: 1, doc: 1 } },
  programs: { git: 'git' },
}

describe('système: corps du PUT', () => {
  it('sends only the changed leaves, nested, trimmed, without the read-only section', () => {
    let draft = setAt(BASE, 'gateway.max_live_sessions', 8)
    draft = setAt(draft, 'memory.source_weights.doc', 0.5)
    draft = setAt(draft, 'programs.git', '/usr/bin/git')
    expect(putBody(BASE, draft)).toEqual({ system: { gateway: { max_live_sessions: 8 }, memory: { source_weights: { doc: 0.5 } } } })
    expect(putBody(BASE, BASE)).toBeNull()
    expect(putBody({ agents: { pr_fix_model: 'a' } }, { agents: { pr_fix_model: ' a ' } })).toBeNull()
  })

  it('includes keys the base lacks', () => {
    expect(diffBody({ caches: { a: 1 } }, { caches: { a: 1, b: 2 } })).toEqual({ caches: { b: 2 } })
  })

  it('keeps edited leaves when a refetch brings new values', () => {
    const draft = setAt(BASE, 'gateway.max_live_sessions', 8)
    const fresh = { ...BASE, gateway: { max_live_sessions: 32, max_open_streams: 100 } }
    const merged = mergeRefresh(draft, touchedPaths(BASE, draft), fresh)
    expect(merged).toEqual({ ...BASE, gateway: { max_live_sessions: 8, max_open_streams: 100 } })
  })
})

describe('système: bornes et types', () => {
  const limits = { memory: { mmr_lambda: { min: 0, max: 1 }, hook_k: { min: 1, max: 50 } } }
  it('reads the range from the limits, with a ratio fallback without limits', () => {
    expect(fieldRange(limits, 'memory.hook_k')).toEqual([1, 50])
    expect(rangeText(limits, 'memory.hook_k')).toBe('plage : 1 – 50')
    expect(fieldRange(undefined, 'memory.mmr_lambda')).toEqual([0, 1])
  })

  it('treats a whole ratio as a float', () => {
    expect(fieldKind('memory.mmr_lambda', 1, {}, limits)).toBe('float')
    expect(fieldKind('memory.hook_k', 12, {}, limits)).toBe('integer')
    expect(fieldKind('memory.hook_k', 12, { memory: { hook_k: 12.5 } }, limits)).toBe('float')
  })

  it('maps « path: message » validation lines to fields', () => {
    expect(fieldIssues(['gateway.max_live_sessions: trop grand', 'plage invalide']).get('gateway.max_live_sessions')).toBe('trop grand')
  })
})
