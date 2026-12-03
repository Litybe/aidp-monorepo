import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { mockApi, renderPage } from '../../test/harness'
import SettingsPage from './SettingsPage'

const open = (section?: string) => renderPage(SettingsPage, { pattern: '/settings', url: section ? `/settings?section=${section}` : '/settings' })
const save = () => screen.getByRole('button', { name: 'Enregistrer' })
const puts = (calls: { method: string; body: unknown }[]) => calls.filter((call) => call.method === 'PUT').map((call) => call.body)

afterEach(() => vi.restoreAllMocks())

const GENERAL = {
  values: { daemon: { max_chain_depth: 5 } },
  effective: {
    daemon: { max_chain_depth: 5, automation_max_utilization: 0.9, allowed_origins: ['http://tauri.localhost'] },
    sessions: { max_parallel: 3, auto_close: null, default_permission_mode: 'default' },
  },
  env: { 'daemon.allowed_origins': 'AIDP_ALLOWED_ORIGINS' },
  defaults: { daemon: { max_chain_depth: 3, automation_max_utilization: 0.9 }, sessions: { max_parallel: 3, auto_close: null, default_permission_mode: 'default' } },
  restart: ['daemon.allowed_origins'],
}

describe('Réglages: navigation', () => {
  it('opens Général by default, switches section and keeps it in the URL', async () => {
    mockApi({ 'GET /settings/general': { body: GENERAL } })
    open()
    expect(await screen.findByRole('region', { name: 'Général' })).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Avancé' }))
    expect(await screen.findByRole('region', { name: 'Avancé' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Général' })).not.toBeInTheDocument()
  })

  it('opens the section named by the URL', async () => {
    mockApi({})
    open('systeme')
    expect(await screen.findByRole('region', { name: 'Système' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Système' })).toHaveAttribute('aria-current', 'page')
  })

  it('asks before leaving a section with unsaved changes', async () => {
    mockApi({ 'GET /settings/general': { body: GENERAL } })
    const confirm = vi.spyOn(window, 'confirm').mockReturnValue(false)
    open('general')
    fireEvent.change(await screen.findByLabelText(/Profondeur maximale/), { target: { value: '7' } })
    expect(await screen.findByText('modifications non enregistrées')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Projets' }))
    expect(confirm).toHaveBeenCalledTimes(1)
    expect(screen.getByRole('region', { name: 'Général' })).toBeInTheDocument()
    confirm.mockReturnValue(true)
    await userEvent.click(screen.getByRole('button', { name: 'Projets' }))
    expect(await screen.findByRole('region', { name: 'Projets' })).toBeInTheDocument()
  })
})

describe('Réglages: Général', () => {
  it('sends only the changed keys, nested, and null to reset one', async () => {
    const calls = mockApi({
      'GET /settings/general': { body: GENERAL },
      'PUT /settings/general': (call) => {
        const sent = call.body as { daemon: object; sessions?: object }
        return { body: { ...GENERAL, values: { daemon: { max_chain_depth: 5, ...sent.daemon }, sessions: sent.sessions ?? {} }, reloadRequired: false } }
      },
    })
    open('general')
    fireEvent.change(await screen.findByLabelText(/Profondeur maximale/), { target: { value: '7' } })
    fireEvent.change(screen.getByLabelText(/Plafond d’utilisation/), { target: { value: '80' } })
    await userEvent.selectOptions(screen.getByLabelText('Fermeture automatique des sessions'), 'Toujours')
    await userEvent.selectOptions(screen.getByLabelText(/Mode de permission/), 'plan')
    await userEvent.click(save())
    await waitFor(() => expect(puts(calls)).toHaveLength(1))
    expect(puts(calls)[0]).toEqual({
      daemon: { max_chain_depth: 7, automation_max_utilization: 0.8 },
      sessions: { auto_close: true, default_permission_mode: 'plan' },
    })
    expect(await screen.findByText('Enregistré.')).toBeInTheDocument()
    await userEvent.click((await screen.findAllByRole('button', { name: 'Rétablir le défaut' }))[0]!)
    await userEvent.click(save())
    await waitFor(() => expect(puts(calls)).toHaveLength(2))
    expect(puts(calls)[1]).toEqual({ daemon: { max_chain_depth: null } })
  })

  it('disables a field overridden by an environment variable and flags restart keys', async () => {
    mockApi({ 'GET /settings/general': { body: GENERAL } })
    open('general')
    expect(await screen.findByText('défini par la variable AIDP_ALLOWED_ORIGINS')).toBeInTheDocument()
    expect(screen.getByText('http://tauri.localhost')).toBeInTheDocument()
    expect(screen.queryByLabelText('Ajouter (Origines autorisées)')).not.toBeInTheDocument()
    expect(screen.getByText('redémarrage requis')).toBeInTheDocument()
  })

  it('shows the restart notice and field errors of a 400', async () => {
    mockApi({
      'GET /settings/general': { body: { ...GENERAL, env: {} } },
      'PUT /settings/general': { status: 400, body: { error: 'invalid', issues: [{ key: 'daemon.max_chain_depth', message: 'entre 1 et 10' }] } },
    })
    open('general')
    fireEvent.change(await screen.findByLabelText(/Profondeur maximale/), { target: { value: '7' } })
    await userEvent.click(save())
    expect(await screen.findByText('entre 1 et 10')).toBeInTheDocument()
  })

  it('adds an allowed origin as a chip', async () => {
    const calls = mockApi({
      'GET /settings/general': { body: { ...GENERAL, env: {} } },
      'PUT /settings/general': { body: { ...GENERAL, env: {}, reloadRequired: true } },
    })
    open('general')
    await userEvent.type(await screen.findByLabelText('Ajouter (Origines autorisées)'), 'https://app.example{Enter}')
    await userEvent.click(save())
    await waitFor(() => expect(puts(calls)).toHaveLength(1))
    expect(puts(calls)[0]).toEqual({ daemon: { allowed_origins: ['http://tauri.localhost', 'https://app.example'] } })
    expect(await screen.findByText('Redémarrage du daemon requis pour appliquer ces réglages.')).toBeInTheDocument()
  })
})

describe('Réglages: Projets', () => {
  const PROJECT = { id: 'p1', name: 'Pixelhood', path: 'C:/p', runsCount: 0, testCheckout: 'C:/t' }

  it('saves the test checkout, clears it with null, adds, discovers and removes after a confirm', async () => {
    const calls = mockApi({
      'GET /projects': { body: [PROJECT] },
      'GET /settings/general': { body: GENERAL },
      'PUT /projects/p1': { body: PROJECT },
      'POST /projects': { body: { id: 'p2', name: 'Autre', path: 'D:/autre', runsCount: 0 } },
      'POST /projects/discover': { body: [] },
      'DELETE /projects/p1': { body: {} },
    })
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    open('projets')
    const test = await screen.findByLabelText(/Dossier de test/)
    expect(test).toHaveValue('C:/t')
    fireEvent.change(test, { target: { value: '' } })
    await userEvent.click(screen.getByRole('button', { name: 'Enregistrer Pixelhood' }))
    await waitFor(() => expect(puts(calls)).toEqual([{ path: 'C:/p', testCheckout: null }]))
    await userEvent.type(screen.getByLabelText('Dossier du nouveau projet'), 'D:/autre')
    await userEvent.click(screen.getByRole('button', { name: 'Ajouter un projet' }))
    await waitFor(() => expect(calls.find((call) => call.method === 'POST' && call.path === '/projects')?.body).toEqual({ path: 'D:/autre' }))
    await userEvent.click(screen.getByRole('button', { name: 'Découvrir les dépôts voisins' }))
    expect(await screen.findByText('Recherche terminée.')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Retirer Pixelhood' }))
    await waitFor(() => expect(calls.some((call) => call.method === 'DELETE' && call.path === '/projects/p1')).toBe(true))
  })

  it('does not remove a project when the confirm is refused, and shows a row error', async () => {
    const calls = mockApi({
      'GET /projects': { body: [PROJECT] },
      'PUT /projects/p1': { status: 409, body: { error: 'chemin introuvable' } },
    })
    vi.spyOn(window, 'confirm').mockReturnValue(false)
    open('projets')
    await userEvent.click(await screen.findByRole('button', { name: 'Retirer Pixelhood' }))
    expect(calls.some((call) => call.method === 'DELETE')).toBe(false)
    fireEvent.change(screen.getByLabelText('Dossier du projet'), { target: { value: 'Z:/x' } })
    await userEvent.click(screen.getByRole('button', { name: 'Enregistrer Pixelhood' }))
    expect(await screen.findByText('chemin introuvable')).toBeInTheDocument()
  })

  it('saves vault and allowed roots through the general endpoint', async () => {
    const calls = mockApi({
      'GET /projects': { body: [] },
      'GET /settings/general': { body: { ...GENERAL, values: { vault: 'D:/V' }, effective: { vault: 'D:/V' }, env: {} } },
      'PUT /settings/general': { body: GENERAL },
    })
    open('projets')
    const vault = await screen.findByLabelText(/Vault \(dossier/)
    expect(vault).toHaveValue('D:/V')
    fireEvent.change(vault, { target: { value: '' } })
    await userEvent.type(screen.getByLabelText('Ajouter (Dossiers autorisés)'), 'D:/A{Enter}')
    await userEvent.click(save())
    await waitFor(() => expect(puts(calls)).toEqual([{ vault: null, daemon: { allowed_roots: ['D:/A'] } }]))
  })
})

describe('Réglages: Système', () => {
  const SYSTEM = {
    system: { gateway: { max_live_sessions: 32 }, programs: { git: 'git' }, network: { read_timeout_seconds: 30 }, memory: { markdown_max_chars: 1000 } },
    defaults: { gateway: { max_live_sessions: 16 }, network: { read_timeout_seconds: 30 }, memory: { markdown_max_chars: 1000 } },
    limits: { gateway: { max_live_sessions: { min: 1, max: 64 } } },
    stored: { gateway: { max_live_sessions: 0 } },
    unknown: ['foo.bar'],
  }

  it('sends only the changed leaf, resets to the default, flags restart and read-only keys', async () => {
    const calls = mockApi({
      'GET /settings/system': { body: SYSTEM },
      'PUT /settings/system': { body: { ...SYSTEM, system: { ...SYSTEM.system, gateway: { max_live_sessions: 8 } }, reloadRequired: false } },
    })
    open('systeme')
    expect(await screen.findByText(/Clés inconnues dans config.yaml \(ignorées\) : foo.bar/)).toBeInTheDocument()
    expect(screen.getByText('modifiable uniquement dans config.yaml')).toBeInTheDocument()
    expect(screen.getByText(/plage : 1 – 64/)).toBeInTheDocument()
    expect(screen.getByText('défaut : 16')).toBeInTheDocument()
    expect(screen.getByText(/inférieur au minimum \(1\)/)).toBeInTheDocument()
    expect(within(screen.getByRole('group', { name: 'Réseau' })).getAllByText('redémarrage requis')).toHaveLength(1)
    expect(screen.getByText('s’applique aux fichiers indexés ensuite')).toBeInTheDocument()
    expect(save()).toBeDisabled()
    fireEvent.change(screen.getByLabelText('Max live sessions'), { target: { value: '8' } })
    expect(screen.getByText('modifié')).toBeInTheDocument()
    await userEvent.click(save())
    await waitFor(() => expect(puts(calls)).toEqual([{ system: { gateway: { max_live_sessions: 8 } } }]))
    await userEvent.click(await screen.findByRole('button', { name: 'Rétablir le défaut' }))
    expect(screen.getByLabelText('Max live sessions')).toHaveValue(16)
    await userEvent.click(screen.getByRole('button', { name: 'Annuler' }))
    expect(screen.getByLabelText('Max live sessions')).toHaveValue(8)
  })
})
