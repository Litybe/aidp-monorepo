export type PermissionMode = 'default' | 'acceptEdits' | 'bypass' | 'plan' | 'auto' | 'dontAsk'

const ALL: readonly PermissionMode[] = ['default', 'acceptEdits', 'bypass', 'plan', 'auto', 'dontAsk']
export const PERMISSION_MODE_LIST = ALL

/** Per provider runner: modes it accepts, and a note when it cannot ask for a manual validation. Unknown runner: everything. */
const BY_RUNNER: Record<string, { modes: readonly PermissionMode[]; note?: string }> = {
  claude: { modes: ALL },
  antigravity: { modes: ['bypass'], note: 'toujours autonome : validation manuelle non supportée' },
  hermes: { modes: ['bypass'], note: 'toujours autonome (--yolo) : validation manuelle non supportée' },
  gemini: { modes: ['acceptEdits', 'bypass', 'plan'], note: 'validation manuelle non supportée' },
}

export const MODE_LABELS: Record<PermissionMode, string> = {
  default: 'Demander (défaut)',
  acceptEdits: 'Accepter les éditions',
  bypass: 'Tout autoriser',
  plan: 'Plan (lecture seule)',
  auto: 'Auto',
  dontAsk: 'Ne jamais demander',
}

export function capabilitiesOf(runner: string | null | undefined): { modes: readonly PermissionMode[]; note?: string } {
  return (runner && BY_RUNNER[runner]) || { modes: ALL }
}
