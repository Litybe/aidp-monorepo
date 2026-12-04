import { act, fireEvent, screen } from '@testing-library/react'
import { mockApi, renderPage } from '../../test/harness'
import { TerminalPane } from './TerminalPane'

describe('TerminalPane dictation', () => {
  afterEach(() => delete (window as unknown as Record<string, unknown>)['AidpSpeech'])
  it('appends dictated text to the line without sending it', async () => {
    const calls = mockApi({})
    const w = window as unknown as Record<string, unknown>
    Object.defineProperty(window, 'isSecureContext', { value: false, configurable: true })
    w['AidpSpeech'] = { start: vi.fn(), stop: vi.fn() }
    const terminal = { id: 't1', title: 'T', cwd: 'C:/p', kind: 'cli', provider: 'claude', alive: true, cols: 80, rows: 24, startedAt: '' }
    renderPage(() => <TerminalPane terminal={terminal} />, { pattern: '/', url: '/' })
    fireEvent.change(await screen.findByLabelText('Commande terminal'), { target: { value: 'ls' } })
    fireEvent.click(screen.getByLabelText('Dicter'))
    act(() => (w['__aidpSpeech'] as (e: unknown) => void)({ type: 'final', text: ' -la ' }))
    expect(screen.getByLabelText('Commande terminal')).toHaveValue('ls -la')
    expect(calls.some((call) => call.method === 'POST')).toBe(false)
  })
})
