// Logs per-step token usage to the session journal. Never alters the step.
import { journal } from './log.js'

export function register(on) {
  const types = new Map()

  on('turn.step', async function* ($, e, next) {
    const result = yield* next(e)
    try {
      if (e.agentId && !types.has(e.agentId)) {
        types.set(e.agentId, (await $.agent.list()).find((a) => a.id === e.agentId)?.type)
      }
      const u = result.usage ?? {}
      ;(await journal($)).append('usage', {
        agentId: e.agentId ?? null,
        agentType: types.get(e.agentId) ?? null,
        model: e.model,
        servedModel: u.model ?? e.model,
        input_tokens: u.input_tokens ?? 0,
        output_tokens: u.output_tokens ?? 0,
        cache_read_input_tokens: u.cache_read_input_tokens ?? 0,
        cache_creation_input_tokens: u.cache_creation_input_tokens ?? 0,
      })
    } catch {}
    return result
  })
}
