import type { SlashCommandItem } from '../../api/types'

export const MAX_SLASH_RESULTS = 10

/** The `/filter` token ending at the cursor: at the text start or after whitespace, with no whitespace between `/` and the cursor. */
export function slashTokenAt(text: string, cursor: number): { start: number; filter: string } | null {
  const before = text.slice(0, cursor)
  const match = /(^|\s)\/(\S*)$/.exec(before)
  if (!match) return null
  return { start: cursor - match[2]!.length - 1, filter: match[2]! }
}

/** Items matching the filter on name or description (case-insensitive), name prefixes first, at most 10. */
export function filterSlashCommands(items: readonly SlashCommandItem[], filter: string): SlashCommandItem[] {
  const f = filter.toLowerCase()
  const starts: SlashCommandItem[] = []
  const contains: SlashCommandItem[] = []
  for (const item of items) {
    const name = item.name.toLowerCase()
    if (name.startsWith(f)) starts.push(item)
    else if (name.includes(f) || (item.description ?? '').toLowerCase().includes(f)) contains.push(item)
  }
  return [...starts, ...contains].slice(0, MAX_SLASH_RESULTS)
}

/** Replaces `/<filter>` (from `start` to `cursor`) by `/<name> `, returning the new text and cursor. */
export function insertSlashCommand(text: string, start: number, cursor: number, name: string): { text: string; cursor: number } {
  const inserted = `/${name} `
  return { text: text.slice(0, start) + inserted + text.slice(cursor), cursor: start + inserted.length }
}
