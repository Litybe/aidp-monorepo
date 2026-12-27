import type { SessionItem } from '../pages/sessions/sessionList'

export interface SessionSectionData {
  /** Stable key, also the persisted fold key (`date:today`, `status:failed`, `project:<id>`). */
  key: string
  label: string
  items: SessionItem[]
}

const FAILED = new Set(['failed', 'cancelled', 'orphaned', 'exited'])

const sessionStatus = (item: SessionItem): string => (item.kind === 'chat' ? item.chat.status : item.remote.status)

/** Date mode: Aujourd'hui / Hier / Plus ancien by last activity (local days). */
export function groupByDate(items: readonly SessionItem[], nowMs: number): SessionSectionData[] {
  const d = new Date(nowMs)
  const todayStart = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  const yesterdayStart = todayStart - 86_400_000
  const sections: SessionSectionData[] = [
    { key: 'date:today', label: "Aujourd'hui", items: [] },
    { key: 'date:yesterday', label: 'Hier', items: [] },
    { key: 'date:older', label: 'Plus ancien', items: [] },
  ]
  for (const item of items) sections[item.at >= todayStart ? 0 : item.at >= yesterdayStart ? 1 : 2]!.items.push(item)
  return sections.filter((section) => section.items.length > 0)
}

/** Status mode: En cours / En attente (waiting for the user) / Terminées / Échouées from the real session statuses. */
export function groupByStatus(items: readonly SessionItem[]): SessionSectionData[] {
  const sections: SessionSectionData[] = [
    { key: 'status:active', label: 'En cours', items: [] },
    { key: 'status:input', label: 'En attente', items: [] },
    { key: 'status:done', label: 'Terminées', items: [] },
    { key: 'status:failed', label: 'Échouées', items: [] },
  ]
  for (const item of items) {
    const at = item.bucket === 'active' ? 0 : item.bucket === 'input' ? 1 : FAILED.has(sessionStatus(item)) ? 3 : 2
    sections[at]!.items.push(item)
  }
  return sections.filter((section) => section.items.length > 0)
}
