/** An extra entry of the right-click menu, supplied by a page for the element carrying `data-ctx-id`. */
export interface ContextAction {
  label: string
  run: () => void
}

const registry = new Map<string, () => ContextAction[]>()

/** Registers the actions of one element (session, ticket). Returns the unregister function. */
export function registerContextActions(id: string, get: () => ContextAction[]): () => void {
  registry.set(id, get)
  return () => {
    if (registry.get(id) === get) registry.delete(id)
  }
}

export const contextActionsFor = (id: string): ContextAction[] => registry.get(id)?.() ?? []
