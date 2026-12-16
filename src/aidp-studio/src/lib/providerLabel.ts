/** The name the UI shows for a provider id; the id itself (`hermes-claude`) stays the routing key. */
export function providerName(id: string): string {
  return id === 'hermes' || id.startsWith('hermes-') ? 'Hermes' : id
}
