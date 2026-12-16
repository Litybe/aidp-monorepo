import { describe, expect, it } from 'vitest'
import type { SessionInfo } from '../api/types'
import { buildSessionList } from '../pages/sessions/sessionList'
import { groupByDate, groupByStatus } from './sessionGroups'

const NOW = new Date(2026, 11, 16, 15, 0).getTime()
const chat = (id: string, status: string, startedAt: Date, extra: Partial<SessionInfo> = {}) => ({ id, status, startedAt: startedAt.toISOString(), ...extra }) as SessionInfo
const items = buildSessionList(
  [
    chat('run', 'running', new Date(2026, 11, 16, 14)),
    chat('wait', 'waiting_user', new Date(2026, 11, 15, 10)),
    chat('ok', 'done', new Date(2026, 11, 15, 9)),
    chat('ko', 'failed', new Date(2026, 11, 1)),
  ],
  [],
  new Map(),
)

describe('session groups', () => {
  it('groups by date', () => {
    const groups = groupByDate(items, NOW)
    expect(groups.map((g) => [g.label, g.items.map((i) => i.id)])).toEqual([
      ["Aujourd'hui", ['run']],
      ['Hier', ['wait', 'ok']],
      ['Plus ancien', ['ko']],
    ])
  })
  it('groups by real status and drops empty sections', () => {
    const groups = groupByStatus(items)
    expect(groups.map((g) => [g.label, g.items.map((i) => i.id)])).toEqual([
      ['En cours', ['run']],
      ['En attente', ['wait']],
      ['Terminées', ['ok']],
      ['Échouées', ['ko']],
    ])
  })
})
