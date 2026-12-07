import { describe, expect, it } from 'vitest'
import type { SlashCommandItem } from '../../api/types'
import { filterSlashCommands, insertSlashCommand, slashTokenAt } from './slashCommands'

const item = (name: string, description?: string): SlashCommandItem => ({ name, kind: 'skill', ...(description ? { description } : {}) })

describe('slashTokenAt', () => {
  it('detects at start, after space and after newline', () => {
    expect(slashTokenAt('/re', 3)).toEqual({ start: 0, filter: 're' })
    expect(slashTokenAt('hi /re', 6)).toEqual({ start: 3, filter: 're' })
    expect(slashTokenAt('hi\n/', 4)).toEqual({ start: 3, filter: '' })
  })
  it('rejects mid-word, spaced and cursor-past-space tokens', () => {
    expect(slashTokenAt('a/b', 3)).toBeNull()
    expect(slashTokenAt('/re view', 8)).toBeNull()
    expect(slashTokenAt('/re', 0)).toBeNull()
  })
})

describe('filterSlashCommands', () => {
  const items = [item('review', 'check code'), item('pre-review'), item('x', 'REVIEW me'), item('zzz')]
  it('puts prefixes first, matches description case-insensitively', () => {
    expect(filterSlashCommands(items, 'Rev').map((i) => i.name)).toEqual(['review', 'pre-review', 'x'])
  })
  it('caps at 10', () => {
    expect(filterSlashCommands(Array.from({ length: 15 }, (_, i) => item(`a${i}`)), '')).toHaveLength(10)
  })
})

describe('insertSlashCommand', () => {
  it('replaces the filter and moves the cursor', () => {
    expect(insertSlashCommand('hi /re tail', 3, 6, 'review')).toEqual({ text: 'hi /review  tail', cursor: 11 })
  })
})
