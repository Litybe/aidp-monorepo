import { fireEvent, screen } from '@testing-library/react'
import { mockApi, renderPage } from '../test/harness'
import { DaemonIndicator } from './DaemonIndicator'

const IDLE = { current: '8.4.0', latest: '8.4.0', latestTag: 'v8.4.0', available: false, error: null, pendingWhen: null, idle: true, state: 'idle' }

describe('DaemonIndicator update check', () => {
  it('forces a check then reports being up to date', async () => {
    const calls = mockApi({ 'GET /update': { body: IDLE }, 'POST /update/download': { body: IDLE, status: 202 } })
    renderPage(DaemonIndicator)
    fireEvent.click(await screen.findByText('Vérifier les mises à jour'))
    expect(await screen.findByText('À jour')).toBeInTheDocument()
    expect(calls.some((call) => call.method === 'POST' && call.path.endsWith('/update/download'))).toBe(true)
  })

  it('shows the failure message', async () => {
    mockApi({ 'GET /update': { body: IDLE }, 'POST /update/download': { body: { error: 'loopback only' }, status: 403 } })
    renderPage(DaemonIndicator)
    fireEvent.click(await screen.findByText('Vérifier les mises à jour'))
    expect(await screen.findByText('Échec : loopback only')).toBeInTheDocument()
  })
})
