import type { AgentKind } from '../../api/generated/AgentKind'
import { AGENT_KINDS } from '../../lib/agents'

export const ATELIER_TABS = ['mcp', 'skills', 'commands', 'tasks'] as const
export type AtelierTab = (typeof ATELIER_TABS)[number]

export interface AtelierSearch {
  tab?: AtelierTab
  agent?: AgentKind
}

/** `/atelier?tab=…&agent=…`; anything unknown is left out. */
export function atelierSearch(search: Record<string, unknown>): AtelierSearch {
  const tab = ATELIER_TABS.find((id) => id === search['tab'])
  const agent = AGENT_KINDS.find((id) => id === search['agent'])
  return { ...(tab ? { tab } : {}), ...(agent ? { agent } : {}) }
}
