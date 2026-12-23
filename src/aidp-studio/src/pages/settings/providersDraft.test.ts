import { addToChain, draftToPut, envFromToPut, envToPut, isDirty, moveItem, newEnv, newEnvFrom, newRule, previewBody, providerIdProblem, removeAt, removeProvider, viewToDraft } from './providersDraft'
import { providersView } from '../../test/providersFixture'

describe('providersDraft', () => {
  it('round-trips the view into the same PUT body, claude omitted when empty, secrets as keep', () => {
    const view = providersView()
    const body = draftToPut(viewToDraft(view), false)
    expect(body.default).toBe('claude')
    expect(body.providers.map((provider) => provider.id)).toEqual(['free'])
    expect(body.providers[0]?.env).toEqual([{ name: 'ANTHROPIC_AUTH_TOKEN', keep: true }, { name: 'ANTHROPIC_BASE_URL', keep: true }])
    expect(body.providers[0]).not.toHaveProperty('args')
    expect(draftToPut(viewToDraft(providersView({ secretsWritable: true })), true).providers[0]?.args).toEqual([])
    expect(body.routing).toEqual({
      default: ['free', 'claude'],
      rules: [{ name: 'decisions', when: { roles: ['planner'] }, use: ['claude', 'free'] }],
      maxUtilization: 0.95,
      cooldownMinutes: 30,
    })
    expect(isDirty(viewToDraft(view), view)).toBe(false)
  })

  it('sends a retyped secret as value when writable, never when read-only', () => {
    const row = viewToDraft(providersView()).providers[1]?.env[0]
    if (!row) throw new Error('row')
    const typed = { ...row, value: 'sk-new' }
    expect(envToPut([typed], true)).toEqual([{ name: 'ANTHROPIC_AUTH_TOKEN', value: 'sk-new' }])
    expect(envToPut([typed], false)).toEqual([{ name: 'ANTHROPIC_AUTH_TOKEN', keep: true }])
    expect(envToPut([{ ...row, value: '' }], true)).toEqual([{ name: 'ANTHROPIC_AUTH_TOKEN', keep: true }])
  })

  it('drops every new variable when read-only, and a new secret-named one when empty', () => {
    const secret = { ...newEnv(), name: 'MY_API_KEY', value: 'x' }
    const plain = { ...newEnv(), name: 'BASE_URL', value: 'http://x' }
    expect(envToPut([secret, plain], false)).toEqual([])
    expect(envToPut([secret, plain], true)).toEqual([{ name: 'MY_API_KEY', value: 'x' }, { name: 'BASE_URL', value: 'http://x' }])
    expect(envToPut([secret], true)).toEqual([{ name: 'MY_API_KEY', value: 'x' }])
    expect(envToPut([{ ...secret, value: '' }], true)).toEqual([])
  })

  it('omits a removed variable and flags the draft dirty', () => {
    const view = providersView()
    const draft = viewToDraft(view)
    draft.providers[1]!.env = draft.providers[1]!.env.slice(0, 1)
    expect(draftToPut(draft, false).providers[0]?.env).toEqual([{ name: 'ANTHROPIC_AUTH_TOKEN', keep: true }])
    expect(isDirty(draft, view)).toBe(true)
  })

  it('omits empty conditions and parses lists and numbers', () => {
    const view = providersView()
    const draft = viewToDraft(view)
    const rule = { ...newRule(), name: ' r ', templates: ['a', 'b', ''], minChars: '10', use: ['free'] }
    draft.rules = [rule]
    expect(draftToPut(draft, false).routing.rules).toEqual([{ name: 'r', when: { templates: ['a', 'b'], min_prompt_chars: 10 }, use: ['free'] }])
  })

  it('maps the default: claude is null, auto and ids stay', () => {
    const view = providersView({ default: null })
    const draft = viewToDraft(view)
    expect(draft.default).toBe('')
    expect(draftToPut(draft, false).default).toBeNull()
    expect(draftToPut({ ...draft, default: 'auto' }, false).default).toBe('auto')
    expect(viewToDraft(providersView({ default: 'auto' })).default).toBe('auto')
    expect(isDirty({ ...draft, default: 'auto' }, view)).toBe(true)
  })

  it('converts the utilisation percentage and reports bad numbers as null', () => {
    const draft = viewToDraft(providersView())
    expect(draftToPut({ ...draft, maxPercent: '80' }, false).routing.maxUtilization).toBe(0.8)
    expect(draftToPut({ ...draft, maxPercent: '' }, false).routing.maxUtilization).toBeNull()
  })

  it('sends claude when it carries models', () => {
    const draft = viewToDraft(providersView())
    draft.providers[0]!.models = { high: ' x ' }
    expect(draftToPut(draft, false).providers[0]).toMatchObject({ id: 'claude', runner: 'claude', models: { high: 'x' } })
  })

  it('reorders chains and rules, adds once, removes', () => {
    expect(moveItem(['a', 'b', 'c'], 2, -1)).toEqual(['a', 'c', 'b'])
    expect(moveItem(['a', 'b'], 0, -1)).toEqual(['a', 'b'])
    expect(addToChain(['a'], 'a')).toEqual(['a'])
    expect(addToChain(['a'], 'b')).toEqual(['a', 'b'])
    expect(removeAt(['a', 'b'], 0)).toEqual(['b'])
    const draft = viewToDraft(providersView())
    const two = { ...draft, rules: [...draft.rules, { ...newRule(), name: 'second' }] }
    expect(moveItem(two.rules, 1, -1).map((rule) => rule.name)).toEqual(['second', 'decisions'])
  })

  it('removes a provider everywhere and validates new ids', () => {
    const next = removeProvider(viewToDraft(providersView({ default: 'free' })), 'free')
    expect(next.providers.map((provider) => provider.id)).toEqual(['claude'])
    expect(next.chain).toEqual(['claude'])
    expect(next.rules[0]?.use).toEqual(['claude'])
    expect(next.default).toBe('')
    expect(providerIdProblem('auto', [])).toMatch(/réservé/)
    expect(providerIdProblem('free', ['free'])).toMatch(/déjà/)
    expect(providerIdProblem(' ', [])).toMatch(/requis/)
    expect(providerIdProblem('ok', ['free'])).toBeNull()
  })

  it('builds the preview body with the model and only filled fields', () => {
    expect(previewBody({ role: 'planner', model: 'high', kind: '', template: '', stage: ' s ', prompt: '' })).toEqual({ model: 'high', role: 'planner', stage: 's' })
  })

  it('sends env_from links, drops half-filled rows and flags a change as dirty', () => {
    const view = providersView()
    const draft = viewToDraft(view)
    expect(draftToPut(draft, false).providers[0]?.envFrom).toEqual([{ name: 'OPENAI_API_KEY', source: 'FREE_LLM_KEY' }])
    expect(envFromToPut([{ ...newEnvFrom(), name: ' A ', source: ' B ' }, { ...newEnvFrom(), name: 'C' }])).toEqual([{ name: 'A', source: 'B' }])
    draft.providers[1]!.envFrom = [...draft.providers[1]!.envFrom, { ...newEnvFrom(), name: 'X', source: 'Y' }]
    expect(isDirty(draft, view)).toBe(true)
  })
})
