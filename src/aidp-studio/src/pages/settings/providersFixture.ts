import type { ProviderSettings } from '../../api/types/providers'

/** The `GET /settings/providers` example of the daemon. */
export function providersView(overrides: Partial<ProviderSettings> = {}): ProviderSettings {
  return {
    default: 'claude',
    tiers: ['fabulous', 'high', 'medium', 'low'],
    runners: ['claude', 'gemini', 'antigravity', 'hermes'],
    providers: [
      { id: 'claude', builtin: true, runner: 'claude', program: null, args: [], models: {}, env: [], envFrom: [], unenforcedRules: 'refuse', onSubscription: true, found: true, sessionPickable: true, voice: null, version: '2.1.332 (Claude Code)', cooldownUntil: null, unavailableReason: null },
      {
        id: 'free',
        builtin: false,
        runner: 'claude',
        program: null,
        args: [],
        models: { medium: 'auto:coding' },
        env: [
          { name: 'ANTHROPIC_AUTH_TOKEN', secret: true, set: true, value: null },
          { name: 'ANTHROPIC_BASE_URL', secret: false, set: true, value: 'http://127.0.0.1:4000' },
        ],
        envFrom: [{ name: 'OPENAI_API_KEY', source: 'FREE_LLM_KEY', defined: true }],
        unenforcedRules: 'refuse',
        onSubscription: false,
        found: false, sessionPickable: true, voice: null,
        version: null,
        cooldownUntil: '2026-11-27T10:30:00.000Z',
        unavailableReason: 'cooldown until 4102444800000',
      },
    ],
    routing: {
      default: ['free', 'claude'],
      rules: [{ name: 'decisions', when: { roles: ['planner'] }, use: ['claude', 'free'] }],
      maxUtilization: 0.95,
      cooldownMinutes: 30,
    },
    secretsWritable: false,
    ...overrides,
  }
}
