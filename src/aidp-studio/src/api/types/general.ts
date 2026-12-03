// `GET`/`PUT /api/settings/general`: the daemon keys of `~/.aidp/config.json` (env var > config.json > default).

export const PERMISSION_MODES = ['default', 'acceptEdits', 'plan', 'bypassPermissions'] as const
export type StoredPermissionMode = (typeof PERMISSION_MODES)[number]

export interface GeneralValues {
  vault?: string | null
  clone_root?: string | null
  daemon?: {
    allowed_roots?: string[] | null
    allowed_origins?: string[] | null
    max_chain_depth?: number | null
    automation_max_utilization?: number | null
  }
  sessions?: {
    auto_close?: boolean | null
    max_parallel?: number | null
    default_permission_mode?: string | null
  }
}

export interface GeneralSettings {
  values: GeneralValues
  effective: GeneralValues
  /** Dotted key to the env var that overrides it (the field is then read-only). */
  env: Record<string, string>
  defaults: GeneralValues
  /** Dotted keys that need a daemon restart. */
  restart: string[]
}

/** Body of the `PUT`: any subset, `null` removes a key. */
export type GeneralPatch = GeneralValues

export type GeneralReply = GeneralSettings & { reloadRequired?: boolean; changed?: boolean }
