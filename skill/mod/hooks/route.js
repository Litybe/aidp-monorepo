// Routes read-only subagents to Haiku, once per agent at its first turn.step, sticky
// afterwards (prompt cache is per model). Main thread is never rerouted. Logs usage as JSONL.
const DEFAULT_AGENTS = 'Explore,cavecrew-investigator,claude-code-guide,web-fetch'
const isHaiku = (m) => /haiku/i.test(m ?? '')

// Returns the model to route e to, or undefined. Mutates `state` (Map agentId -> model|null).
export function decide(e, state, cfg, type) {
  if (!e.agentId) return undefined
  if (!state.has(e.agentId)) {
    const ok = cfg.enabled && cfg.agents.includes(type) && !isHaiku(e.model)
    state.set(e.agentId, ok ? cfg.model : null)
  }
  return state.get(e.agentId) ?? undefined
}

export function register(on) {
  const state = new Map()
  const types = new Map()

  on('turn.step', async function* ($, e, next) {
    let ev = e
    let type
    let cfg
    try {
      const route = await $.env.get('AIDP_MOD_ROUTE')
      const agents = (await $.env.get('AIDP_MOD_ROUTE_AGENTS')) || DEFAULT_AGENTS
      cfg = {
        enabled: route !== '0',
        model: (await $.env.get('AIDP_MOD_ROUTE_MODEL')) || 'haiku',
        agents: agents.split(',').map((s) => s.trim()).filter(Boolean),
        log: (await $.env.get('AIDP_MOD_USAGE_LOG')) || `${(await $.env.get('TMPDIR')) || '/tmp'}/aidp-mod-usage.jsonl`,
      }
      if (e.agentId && !state.has(e.agentId)) {
        type = (await $.agent.list()).find((a) => a.id === e.agentId)?.type
        types.set(e.agentId, type)
      }
      type = types.get(e.agentId)
      const model = decide(e, state, cfg, type)
      if (model) ev = { ...e, model }
    } catch {
      ev = e
    }

    const result = yield* next(ev)

    try {
      if (cfg) {
        const u = result.usage ?? {}
        const line = JSON.stringify({
          ts: new Date().toISOString(),
          agentId: e.agentId ?? null,
          agentType: type ?? null,
          originalModel: e.model,
          servedModel: u.model ?? ev.model,
          routed: ev !== e,
          input_tokens: u.input_tokens ?? 0,
          output_tokens: u.output_tokens ?? 0,
          cache_read_input_tokens: u.cache_read_input_tokens ?? 0,
          cache_creation_input_tokens: u.cache_creation_input_tokens ?? 0,
        })
        // $.fs has no append: read, then rewrite
        const prev = await $.fs.read(cfg.log).catch(() => '')
        await $.fs.write(cfg.log, prev + line + '\n')
      }
    } catch {}
    return result
  })
}
