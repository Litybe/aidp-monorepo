/** The URL when it is http(s), otherwise undefined: daemon data must never reach an `href` as `javascript:`. */
export function safeUrl(value: string | null | undefined): string | undefined {
  if (!value) return undefined
  try {
    const { protocol } = new URL(value)
    return protocol === 'https:' || protocol === 'http:' ? value : undefined
  } catch {
    return undefined
  }
}
