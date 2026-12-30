import { useMemo, useSyncExternalStore } from 'react'
import { createListeners } from '../../lib/storage'
import type { Attached } from './composerFiles'

interface Draft {
  text: string
  files: Attached[]
  links: string[]
}

type Next<T> = T | ((prev: T) => T)

const EMPTY: Draft = { text: '', files: [], links: [] }
// In memory, not in storage: attached files are too big for it. A page reload drops the drafts.
const drafts = new Map<string, Draft>()
const { subscribe, emit } = createListeners()
let lastFileId = 0

/** Unique across mounts: a restored draft already holds ids. */
export const nextFileId = (): number => ++lastFileId

export function clearComposerDrafts(): void {
  drafts.clear()
  emit()
}

function update<K extends keyof Draft>(key: string, field: K, next: Next<Draft[K]>): void {
  const current = drafts.get(key) ?? EMPTY
  const draft: Draft = { ...current, [field]: typeof next === 'function' ? next(current[field]) : next }
  if (draft.text || draft.files.length || draft.links.length) drafts.set(key, draft)
  else drafts.delete(key)
  emit()
}

/** The unsent message of `key`: it outlives the composer, so leaving the page and coming back keeps it. */
export function useComposerDraft(key: string) {
  const draft = useSyncExternalStore(subscribe, () => drafts.get(key) ?? EMPTY)
  const setters = useMemo(
    () => ({
      setText: (next: Next<string>) => update(key, 'text', next),
      setFiles: (next: Next<Attached[]>) => update(key, 'files', next),
      setLinks: (next: Next<string[]>) => update(key, 'links', next),
    }),
    [key],
  )
  return { ...draft, ...setters }
}
