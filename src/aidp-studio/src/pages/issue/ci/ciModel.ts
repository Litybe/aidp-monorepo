import type { CiPlatformProgress } from '../../../api/generated/CiPlatformProgress'
import type { CiTestProgress } from '../../../api/generated/CiTestProgress'
import type { CiTestsReport } from '../../../api/generated/CiTestsReport'
import type { FlowRun } from '../../../api/types'

const CI_STEPS = ['ci', 'ci_fix']

/** The flow is playing its CI right now. */
export function isAtCiStep(flow: FlowRun): boolean {
  return CI_STEPS.some((id) => flow.steps[id]?.status === 'running')
}

export const isCiStep = (id: string): boolean => CI_STEPS.includes(id)

export function ciCounts(platforms: readonly CiPlatformProgress[]) {
  const sum = (field: 'total' | 'passed' | 'failed' | 'skipped') => platforms.reduce((all, platform) => all + platform[field], 0)
  const [total, passed, failed, skipped] = [sum('total'), sum('passed'), sum('failed'), sum('skipped')]
  const done = passed + failed + skipped
  return { total, passed, failed, skipped, done, remaining: total - done }
}

/** `finished` comes back to `running` when PlayMode starts: no verdict while the CI step runs with one platform. */
export function isCiRunning(report: CiTestsReport, atCiStep: boolean): boolean {
  return report.run.state === 'running' || (report.run.state === 'finished' && atCiStep && report.platforms.length < 2)
}

/** Seconds left from the previous run's durations; null when an unfinished platform has none. */
export function secondsLeft(platforms: readonly CiPlatformProgress[], sinceReport: number): number | null {
  // PlayMode is played last and takes the longest: before it starts, any figure would be far too low.
  if (!platforms.some((platform) => platform.platform === 'PlayMode')) return null
  let left = 0
  for (const platform of platforms) {
    if (platform.finished) continue
    if (platform.previousSeconds === null) return null
    left += Math.max(0, platform.previousSeconds - platform.seconds - sinceReport)
  }
  return left
}

export type CiFilter = 'all' | 'failed' | 'passed' | 'todo'

export interface CiGroup {
  name: string
  tests: CiTestProgress[]
  /** The tests the filter and the search keep. */
  shown: CiTestProgress[]
  done: number
  failed: number
  running: boolean
}

const isTodo = (test: CiTestProgress) => test.status === 'pending' || test.status === 'running'

export function ciGroups(tests: readonly CiTestProgress[], filter: CiFilter, search: string): CiGroup[] {
  const needle = search.trim().toLowerCase()
  const groups = new Map<string, CiGroup>()
  for (const test of tests) {
    let group = groups.get(test.group)
    if (!group) groups.set(test.group, (group = { name: test.group, tests: [], shown: [], done: 0, failed: 0, running: false }))
    group.tests.push(test)
    if (!isTodo(test)) group.done += 1
    if (test.status === 'failed') group.failed += 1
    if (test.status === 'running') group.running = true
    const kept = filter === 'all' || (filter === 'todo' ? isTodo(test) : test.status === filter)
    if (kept && (!needle || test.name.toLowerCase().includes(needle) || test.group.toLowerCase().includes(needle))) group.shown.push(test)
  }
  return [...groups.values()].filter((group) => group.shown.length > 0)
}

/** The test's name without its class. */
export function methodName(test: { name: string; group: string }): string {
  return test.name.startsWith(`${test.group}.`) ? test.name.slice(test.group.length + 1) : test.name
}

export const className = (group: string): string => group.slice(group.lastIndexOf('.') + 1)
