import { fireEvent, screen, waitFor } from '@testing-library/react'
import { mockApi, renderPage } from '../../test/harness'
import SettingsPage from './SettingsPage'

describe('Réglages: chemin d’un projet', () => {
  it('PUTs the new path', async () => {
    const calls = mockApi({
      'GET /projects': { body: [{ id: 'p1', name: 'Pixelhood', path: 'C:/p', runsCount: 0 }] },
      'PUT /projects/p1': { body: { id: 'p1', name: 'Pixelhood', path: 'D:/p', runsCount: 0 } },
    })
    renderPage(SettingsPage, { pattern: '/settings', url: '/settings' })
    fireEvent.change(await screen.findByLabelText('Pixelhood'), { target: { value: 'D:/p' } })
    fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    await waitFor(() => expect(calls.find((call) => call.method === 'PUT')?.body).toEqual({ path: 'D:/p' }))
  })
})
