/** Why the hub refuses a server: Unity is the one lanes forbid. */
export function mcpDeniedReason(server: string): string {
  return server.toLowerCase().replaceAll('_', '-') === 'unity-mcp' ? 'Interdit dans les lanes (worktrees)' : 'Interdit par les règles de lancement'
}
