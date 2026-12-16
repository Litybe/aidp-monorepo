import { fireEvent, screen } from '@testing-library/react'
import { mockApi, renderPage } from '../test/harness'
import { UpdateBanner } from './UpdateBanner'

const BASE = { current: '8.4.0', latest: '8.5.0', latestTag: 'v8.5.0', available: true, error: null, pendingWhen: null, idle: true }

describe('UpdateBanner', () => {
  it('stays hidden when nothing is available', async () => {
    const calls = mockApi({ 'GET /update': { body: { ...BASE, available: false, latest: '8.4.0', state: 'idle' } } })
    renderPage(UpdateBanner)
    await vi.waitFor(() => expect(calls.length).toBeGreaterThan(0))
    expect(screen.queryByTestId('update-banner')).toBeNull()
  })

  it('shows the download in progress without buttons', async () => {
    mockApi({ 'GET /update': { body: { ...BASE, state: 'downloading' } } })
    renderPage(UpdateBanner)
    expect(await screen.findByText('Nouvelle version 8.5.0 · téléchargement…')).toBeInTheDocument()
    expect(screen.queryByText('Installer au repos')).toBeNull()
  })

  it('asks the daemon to install when idle', async () => {
    const calls = mockApi({
      'GET /update': { body: { ...BASE, state: 'downloaded' } },
      'POST /update/apply': { body: { ...BASE, state: 'pending', pendingWhen: 'idle' } },
    })
    renderPage(UpdateBanner)
    fireEvent.click(await screen.findByText('Installer au repos'))
    expect(await screen.findByText('Installation de 8.5.0 dès que AIDP est inactif')).toBeInTheDocument()
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({ when: 'idle' })
  })

  it('installs now only after a confirmation', async () => {
    const calls = mockApi({
      'GET /update': { body: { ...BASE, state: 'downloaded' } },
      'POST /update/apply': { body: { ...BASE, state: 'pending', pendingWhen: 'now' } },
    })
    const confirm = vi.spyOn(window, 'confirm').mockReturnValueOnce(false).mockReturnValueOnce(true)
    renderPage(UpdateBanner)
    const button = await screen.findByText('Installer maintenant')
    fireEvent.click(button)
    expect(calls.some((call) => call.method === 'POST')).toBe(false)
    fireEvent.click(button)
    expect(await screen.findByText('Installation de 8.5.0 en cours…')).toBeInTheDocument()
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({ when: 'now' })
    confirm.mockRestore()
  })

  it('shows the error of a failed update', async () => {
    mockApi({ 'GET /update': { body: { ...BASE, state: 'error', error: 'sha256 mismatch' } } })
    renderPage(UpdateBanner)
    expect(await screen.findByText('Mise à jour impossible : sha256 mismatch')).toBeInTheDocument()
    expect(screen.getByText('Réessayer')).toBeInTheDocument()
  })

  it('offers a retry on a failed check even when no newer version is known', async () => {
    mockApi({ 'GET /update': { body: { ...BASE, available: false, latest: null, state: 'error', error: 'spawn failed' } } })
    renderPage(UpdateBanner)
    expect(await screen.findByText('Réessayer')).toBeInTheDocument()
  })
})
