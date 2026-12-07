export type PermissionMode = 'default' | 'acceptEdits' | 'bypass' | 'plan' | 'auto' | 'dontAsk'

export const MODE_LABELS: Record<PermissionMode, string> = {
  default: 'Demander (défaut)',
  acceptEdits: 'Accepter les éditions',
  bypass: 'Tout autoriser',
  plan: 'Plan (lecture seule)',
  auto: 'Auto',
  dontAsk: 'Ne jamais demander',
}
