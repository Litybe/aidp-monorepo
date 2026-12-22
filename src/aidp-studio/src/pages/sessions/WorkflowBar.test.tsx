import { fireEvent, screen, waitFor } from '@testing-library/react'
import { mockApi, renderPage } from '../../test/harness'
import SessionPage from './SessionPage'

const stage = (over: object) => ({ id: 'w1', title: 'r1 / executor', target: 'GH-1', provider: 'claude', status: 'running', autoClose: true, origin: { kind: 'run', ref: 'r1', label: 'executor' }, ...over })
const flow = (status: string) => ({ key: 'GH-1', status, current: 'dev', def: { id: 'f', version: 1, steps: [] }, steps: { dev: { status } } })
const open = () => renderPage(SessionPage, { pattern: '/sessions/$id', url: '/sessions/w1' })

describe('WorkflowBar', () => {
  it('locks the message bar until the user takes the session over', async () => {
    const calls = mockApi({ 'GET /sessions/w1': { body: stage({}) }, 'POST /sessions/w1/take-over': { body: { ok: true } } })
    open()
    fireEvent.click(await screen.findByRole('button', { name: 'Prendre la main' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions/w1/take-over')).toBe(true))
    expect(screen.getByLabelText('Message à claude')).toBeDisabled()
    expect(screen.getByRole('link', { name: 'GH-1' })).toHaveAttribute('href', '/issue/GH-1')
  })

  it('opens the message bar of a taken over session and hands it back', async () => {
    const calls = mockApi({ 'GET /sessions/w1': { body: stage({ status: 'idle', autoClose: false }) }, 'POST /sessions/w1/hand-back': { body: { ok: true } } })
    open()
    fireEvent.click(await screen.findByRole('button', { name: 'Rendre la main' }))
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions/w1/hand-back')).toBe(true))
    expect(screen.getByLabelText('Message à claude')).toBeEnabled()
  })

  it('resumes a failed stage in a chat and retries its step', async () => {
    const calls = mockApi({
      'GET /sessions/w1': { body: stage({ status: 'failed' }) },
      'GET /flows/GH-1': { body: flow('failed') },
      'POST /flows/GH-1/steps/dev/retry': { body: {} },
      'POST /sessions/w1/resume': { body: { id: 'c2', status: 'running' } },
    })
    open()
    fireEvent.click(await screen.findByRole('button', { name: "Relancer l'étape" }))
    await waitFor(() => expect(calls.some((call) => call.path === '/flows/GH-1/steps/dev/retry')).toBe(true))
    fireEvent.click(screen.getByRole('button', { name: 'Reprendre' }))
    await waitFor(() => expect(calls.find((call) => call.path === '/sessions/w1/resume')?.body).toMatchObject({ autoClose: false, title: 'GH-1 · executor', prompt: expect.stringContaining('attends sa consigne') as string }))
  })

  it('waits for the end of the resumed chat before the step can be retried', async () => {
    mockApi({ 'GET /sessions/w1': { body: stage({ status: 'idle', autoClose: false, origin: { kind: 'studio-chat' } }) }, 'GET /flows/GH-1': { body: flow('failed') } })
    open()
    expect(await screen.findByText('Étape dev en échec.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: "Relancer l'étape" })).toBeNull()
  })
})
