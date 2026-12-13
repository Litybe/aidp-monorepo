/** The `@filter` token ending at the cursor: at the text start or after whitespace, with no whitespace between `@` and the cursor. */
export function mentionTokenAt(text: string, cursor: number): { start: number; filter: string } | null {
  const before = text.slice(0, cursor)
  const match = /(^|\s)@(\S*)$/.exec(before)
  if (!match) return null
  return { start: cursor - match[2]!.length - 1, filter: match[2]! }
}

/** Replaces `@<filter>` (from `start` to `cursor`) by `@<path> `, returning the new text and cursor. */
export function insertMention(text: string, start: number, cursor: number, path: string): { text: string; cursor: number } {
  const inserted = `@${path} `
  return { text: text.slice(0, start) + inserted + text.slice(cursor), cursor: start + inserted.length }
}
