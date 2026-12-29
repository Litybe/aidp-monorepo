import type { AgentKind } from '../api/generated/AgentKind'

export const AGENT_LABELS: Record<AgentKind, string> = { claude: 'Claude', hermes: 'Hermes', agy: 'Antigravity' }

export const AGENT_KINDS = Object.keys(AGENT_LABELS) as AgentKind[]

/** The agent whose configuration a session of `provider` reads; null for a provider the daemon does not read. */
export function agentOfProvider(provider: string): AgentKind | null {
  if (provider === 'antigravity') return 'agy'
  return AGENT_KINDS.find((agent) => provider === agent || provider.startsWith(`${agent}-`)) ?? null
}
