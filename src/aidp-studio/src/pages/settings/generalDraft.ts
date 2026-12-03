import { useState } from 'react'
import type { GeneralPatch, GeneralSettings, GeneralValues } from '../../api/types/general'

export type GeneralKey =
  | 'vault'
  | 'clone_root'
  | 'daemon.allowed_roots'
  | 'daemon.allowed_origins'
  | 'daemon.max_chain_depth'
  | 'daemon.automation_max_utilization'
  | 'sessions.auto_close'
  | 'sessions.max_parallel'
  | 'sessions.default_permission_mode'

type Tree = Record<string, unknown>

/** The value at a dotted key; `null` when absent. */
export function getKey(values: GeneralValues | undefined, key: GeneralKey): unknown {
  let cur: unknown = values
  for (const part of key.split('.')) {
    if (typeof cur !== 'object' || cur === null) return null
    cur = (cur as Tree)[part]
  }
  return cur ?? null
}

/** The `PUT` body for the keys whose draft differs from what config.json holds: nested, `null` resets a key. */
export function generalPatch(values: GeneralValues, draft: Readonly<Record<string, unknown>>, keys: readonly GeneralKey[]): GeneralPatch | null {
  const patch: Tree = {}
  for (const key of keys) {
    const next = draft[key] ?? null
    if (JSON.stringify(next) === JSON.stringify(getKey(values, key))) continue
    const [head, tail] = key.split('.') as [string, string | undefined]
    if (tail === undefined) patch[head] = next
    else patch[head] = { ...(patch[head] as Tree | undefined), [tail]: next }
  }
  return Object.keys(patch).length > 0 ? (patch as GeneralPatch) : null
}

/** A draft of some keys of `/api/settings/general`: `null` means « not set, use the default ». */
export function useGeneralDraft(settings: GeneralSettings, keys: readonly GeneralKey[]) {
  const initial = () => Object.fromEntries(keys.map((key) => [key, getKey(settings.values, key)]))
  const [draft, setDraft] = useState<Record<string, unknown>>(initial)
  // A new reply (after a save, or another tab) replaces the draft when nothing is being edited.
  const [seen, setSeen] = useState(settings)
  const patch = generalPatch(settings.values, draft, keys)
  if (seen !== settings) {
    setSeen(settings)
    if (generalPatch(seen.values, draft, keys) === null) setDraft(initial())
  }
  return {
    patch,
    dirty: patch !== null,
    /** The value to show: the draft, else what the daemon uses (env or default included). */
    shown: (key: GeneralKey): unknown => draft[key] ?? getKey(settings.effective, key),
    isSet: (key: GeneralKey): boolean => (draft[key] ?? null) !== null,
    set: (key: GeneralKey, value: unknown) => setDraft((current) => ({ ...current, [key]: value })),
    cancel: () => setDraft(initial()),
    defaultOf: (key: GeneralKey): unknown => getKey(settings.defaults, key),
  }
}
