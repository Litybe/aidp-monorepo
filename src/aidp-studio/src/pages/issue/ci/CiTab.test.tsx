import { stepState } from '../../../test/steps'
import { fireEvent, screen, within } from '@testing-library/react'
import type { CiTestProgress } from '../../../api/generated/CiTestProgress'
import type { CiTestStatus } from '../../../api/generated/CiTestStatus'
import type { CiTestsReport } from '../../../api/generated/CiTestsReport'
import type { FlowRun } from '../../../api/types'
import { keysForEvent } from '../../../realtime/invalidation'
import { mockApi, renderPage } from '../../../test/harness'
import IssuePage from '../IssuePage'
import { secondsLeft } from './ciModel'

const test_ = (group: string, method: string, status: CiTestStatus, message: string | null = null): CiTestProgress => ({
  name: `${group}.${method}`,
  group,
  status,
  seconds: 1,
  message,
  stack: null,
  flaky: false,
})

const report: CiTestsReport = {
  run: { id: '1', url: 'https://github.com/o/r/actions/runs/1', branch: 'feat/GH-12', startedAt: '2026-12-30T10:00:00Z', updatedAt: '2026-12-30T10:05:00Z', state: 'running' },
  platforms: [
    {
      platform: 'PlayMode',
      total: 4,
      passed: 1,
      failed: 1,
      skipped: 0,
      current: { name: 'Game.Tests.Dash.Third', startedAt: '2026-12-30T10:04:00Z' },
      finished: false,
      seconds: 100,
      previousSeconds: 400,
      tests: [
        test_('Game.Tests.Jump', 'Lands', 'passed'),
        test_('Game.Tests.Dash', 'Moves', 'failed', 'Expected: True'),
        test_('Game.Tests.Dash', 'Third', 'running'),
        test_('Game.Tests.Dash', 'Fourth', 'pending'),
      ],
    },
  ],
}

const flow: FlowRun = {
  key: 'GH-12',
  def: { id: 'dev-unity', version: 1, steps: [{ id: 'ci', phase: 'test' }] },
  status: 'running',
  current: 'ci',
  steps: { ci: stepState({ status: 'running' }) },
  sessions: {},
}

const open = (tab: string, ci: CiTestsReport | null = report) => {
  mockApi({
    'GET /tickets/GH-12': { body: { ticket: { key: 'GH-12', summary: 'Dash', status: 'in-review', githubNumber: 12, route: 'code' }, body: '' } },
    'GET /flows/GH-12': { body: flow },
    'GET /flows/GH-12/ci-tests': { body: ci },
  })
  return renderPage(IssuePage, { pattern: '/issue/$key', url: `/issue/GH-12?tab=${tab}` })
}

describe('CI tab', () => {
  it('shows progress, failures and a collapsed list that filters', async () => {
    open('ci')
    expect(await screen.findByText('Tests PlayMode en cours')).toBeInTheDocument()
    expect(screen.getByRole('progressbar', { name: 'PlayMode' })).toHaveAttribute('aria-valuenow', '2')
    expect(screen.getByText('CI 2/4 ·', { exact: false })).toBeInTheDocument()
    expect(screen.getByRole('tab', { name: /CI.*1 test\(s\) KO/ })).toBeInTheDocument()
    expect(within(screen.getByRole('region', { name: 'Échecs' })).getByText('Expected: True')).toBeInTheDocument()
    expect(screen.queryByText('Lands')).not.toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Game\.Tests\.Jump/ }))
    expect(screen.getByText('Lands')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'KO' }))
    expect(screen.queryByRole('button', { name: /Game\.Tests\.Jump/ })).not.toBeInTheDocument()
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'absent' } })
    expect(await screen.findByText('Aucun test ne correspond.')).toBeInTheDocument()
  })

  it('waits for the tests when the flow is at its CI step', async () => {
    open('ci', null)
    expect(await screen.findByText('En attente du démarrage des tests')).toBeInTheDocument()
    expect(screen.getByText('CI en attente')).toBeInTheDocument()
  })

  it('is opened from the CI step of the timeline', async () => {
    open('deroule')
    fireEvent.click((await screen.findAllByRole('link', { name: "l'onglet CI →" }))[0]!)
    expect(await screen.findByText('Tests PlayMode en cours')).toBeInTheDocument()
  })

  it('estimates the time left and refreshes on its event', () => {
    expect(secondsLeft(report.platforms, 10)).toBe(290)
    expect(keysForEvent({ type: 'ci.tests_changed', data: { key: 'GH-12' } } as never)).toEqual([['flow', 'GH-12', 'ci-tests']])
  })
})
