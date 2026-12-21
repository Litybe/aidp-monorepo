/** The name the UI shows for a provider id; the id itself (`hermes-claude`) stays the routing key. */
export function providerName(id: string): string {
  return id === 'hermes' || id.startsWith('hermes-') ? 'Hermes' : id
}

/** Short display label for a model id (`claude-sonnet-5-5` -> `Sonnet 5.5`). */
export function modelLabel(raw?: string | null): string {
  const trimmed = raw?.trim() ?? ''
  if (!trimmed) return ''
  if (trimmed.includes(' ')) return trimmed
  const slash = trimmed.lastIndexOf('/')
  let name = slash >= 0 ? trimmed.slice(slash + 1) : trimmed
  const colon = name.indexOf(':')
  if (colon >= 0) name = name.slice(0, colon)
  name = name.replace(/^claude-/i, '').replace(/(\d)-(?=\d)/g, '$1.')
  return name
    .split('-')
    .filter(Boolean)
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join(' ')
}
