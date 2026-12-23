import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { mockFetch, renderPage } from '../../test/render'
import { providersView } from '../../test/providersFixture'
import { ProvidersProvider, ProvidersSection, RoutingMatrixSection } from './ProvidersCard'

function ProvidersCard() {
  return (
    <ProvidersProvider>
      <ProvidersSection />
      <RoutingMatrixSection />
    </ProvidersProvider>
  )
}

/** Both sections share one draft and one save: each has its own « Enregistrer ». */
const saveButton = () => screen.getAllByRole('button', { name: 'Enregistrer' })[0]!

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

const GET = 'GET /settings/providers'
const PUT = 'PUT /settings/providers'

describe('ProvidersCard', () => {
  it('renders providers, state pills and read-only secrets when secretsWritable is false', async () => {
    mockFetch({ [GET]: { body: providersView() } })
    renderPage(<ProvidersCard />)
    const claude = await screen.findByRole('group', { name: 'Fournisseur claude' })
    expect(within(claude).getByText(/programme trouvé · 2\.1\.332/)).toBeInTheDocument()
    expect(within(claude).getByText('abonnement')).toBeInTheDocument()
    const free = screen.getByRole('group', { name: 'Fournisseur free' })
    expect(within(free).getByText('programme introuvable')).toBeInTheDocument()
    expect(within(free).getByText(/en pause jusqu’à/)).toBeInTheDocument()
    expect(within(free).getByLabelText('Modèle medium de free')).toHaveValue('auto:coding')
    expect(within(free).getByText('définie')).toBeInTheDocument()
    expect(within(free).getByText(/uniquement depuis le PC du daemon/)).toBeInTheDocument()
    expect(within(free).queryByLabelText('Valeur de la variable 1 de free')).not.toBeInTheDocument()
    expect(within(free).getByLabelText('Valeur de la variable 2 de free')).toHaveValue('http://127.0.0.1:4000')
    expect(saveButton()).toBeDisabled()
  })

  it('renders program, arguments, variables and providers read-only away from the daemon PC', async () => {
    mockFetch({ [GET]: { body: providersView() } })
    renderPage(<ProvidersCard />)
    const free = await screen.findByRole('group', { name: 'Fournisseur free' })
    expect(within(free).getByLabelText('Programme de free')).toHaveAttribute('readonly')
    expect(within(free).getByLabelText('Arguments de free')).toHaveAttribute('readonly')
    expect(within(free).getByLabelText('Runner de free')).toBeDisabled()
    expect(within(free).getByLabelText('Valeur de la variable 2 de free')).toHaveAttribute('readonly')
    expect(within(free).queryByRole('button', { name: /Ajouter une variable/ })).not.toBeInTheDocument()
    expect(within(free).queryByRole('button', { name: /Retirer/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Ajouter un fournisseur' })).not.toBeInTheDocument()
    expect(screen.getByText(/se modifient uniquement depuis le PC du daemon/)).toBeInTheDocument()
  })

  it('shows one muted line on an older daemon', async () => {
    mockFetch({})
    renderPage(<ProvidersCard />)
    expect(await screen.findByText('Le daemon ne gère pas encore les fournisseurs (mise à jour requise)')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Enregistrer' })).not.toBeInTheDocument()
  })

  it('shows a 409 message and no save button', async () => {
    mockFetch({ [GET]: { status: 409, body: { error: 'config.json illisible', code: 'conflict' } } })
    renderPage(<ProvidersCard />)
    expect(await screen.findByRole('alert')).toHaveTextContent('config.json illisible')
    expect(screen.queryByRole('button', { name: 'Enregistrer' })).not.toBeInTheDocument()
  })

  it('saves the expected body, with keep for the stored secret', async () => {
    const calls = mockFetch({
      [GET]: { body: providersView() },
      [PUT]: (call) => ({ body: { ...providersView(), default: (call.body as { default: string }).default } }),
    })
    renderPage(<ProvidersCard />)
    await screen.findByRole('group', { name: 'Fournisseur free' })
    await userEvent.selectOptions(screen.getByLabelText('Fournisseur par défaut'), 'auto')
    await userEvent.click(screen.getByRole('button', { name: 'Descendre free (Chaîne par défaut)' }))
    await userEvent.click(saveButton())
    await waitFor(() => expect(calls.some((call) => call.method === 'PUT')).toBe(true))
    const put = calls.find((call) => call.method === 'PUT')
    expect(put?.body).toEqual({
      default: 'auto',
      providers: [
        {
          id: 'free',
          runner: 'claude',
          program: null,
          models: { medium: 'auto:coding' },
          env: [{ name: 'ANTHROPIC_AUTH_TOKEN', keep: true }, { name: 'ANTHROPIC_BASE_URL', keep: true }],
          envFrom: [{ name: 'OPENAI_API_KEY', source: 'FREE_LLM_KEY' }],
        },
      ],
      routing: {
        default: ['claude', 'free'],
        rules: [{ name: 'decisions', when: { roles: ['planner'] }, use: ['claude', 'free'] }],
        maxUtilization: 0.95,
        cooldownMinutes: 30,
      },
    })
    expect((await screen.findAllByText('Enregistré.')).length).toBeGreaterThan(0)
    await waitFor(() => expect(saveButton()).toBeDisabled())
  })

  it('accepts a typed secret only when secretsWritable and sends it as value', async () => {
    const calls = mockFetch({ [GET]: { body: providersView({ secretsWritable: true }) }, [PUT]: { body: providersView({ secretsWritable: true }) } })
    renderPage(<ProvidersCard />)
    const input = await screen.findByLabelText('Valeur de la variable 1 de free')
    expect(input).toHaveAttribute('type', 'password')
    expect(input).toHaveAttribute('placeholder', 'définie')
    await userEvent.type(input, 'sk-123')
    await userEvent.click(saveButton())
    await waitFor(() => expect(calls.some((call) => call.method === 'PUT')).toBe(true))
    const body = calls.find((call) => call.method === 'PUT')?.body as { providers: { env: unknown[] }[] }
    expect(body.providers[0]?.env[0]).toEqual({ name: 'ANTHROPIC_AUTH_TOKEN', value: 'sk-123' })
  })

  it('edits an env_from link from the daemon PC, shows whether the daemon defines it and sends names only', async () => {
    const calls = mockFetch({ [GET]: { body: providersView({ secretsWritable: true }) }, [PUT]: { body: providersView({ secretsWritable: true }) } })
    renderPage(<ProvidersCard />)
    const free = await screen.findByRole('group', { name: 'Fournisseur free' })
    expect(within(free).getByText(/jamais sa valeur/)).toBeInTheDocument()
    expect(within(free).getByLabelText('Variable de l’agent 1 de free')).toHaveValue('OPENAI_API_KEY')
    expect(within(free).getByText('définie dans le daemon')).toBeInTheDocument()
    await userEvent.clear(within(free).getByLabelText('Variable du daemon 1 de free'))
    await userEvent.type(within(free).getByLabelText('Variable du daemon 1 de free'), 'OTHER_KEY')
    expect(within(free).getByText('non définie dans le daemon')).toBeInTheDocument()
    await userEvent.click(saveButton())
    await waitFor(() => expect(calls.some((call) => call.method === 'PUT')).toBe(true))
    const body = calls.find((call) => call.method === 'PUT')?.body as { providers: { envFrom: unknown[] }[] }
    expect(body.providers[0]?.envFrom).toEqual([{ name: 'OPENAI_API_KEY', source: 'OTHER_KEY' }])
  })

  it('shows 400 errors next to their field', async () => {
    mockFetch({
      [GET]: { body: providersView() },
      [PUT]: {
        status: 400,
        body: {
          error: 'invalid provider settings',
          code: 'invalid_settings',
          errors: [
            { path: 'providers.free.runner', message: 'runner inconnu' },
            { path: 'routing.rules.0.use', message: 'fournisseur inconnu' },
          ],
        },
      },
    })
    renderPage(<ProvidersCard />)
    const free = await screen.findByRole('group', { name: 'Fournisseur free' })
    await userEvent.type(within(free).getByLabelText('Modèle high de free'), 'x')
    await userEvent.click(saveButton())
    expect(await within(free).findByText('runner inconnu')).toBeInTheDocument()
    const rule = screen.getByRole('listitem', { name: 'Règle 1' })
    expect(within(rule).getByText('fournisseur inconnu')).toBeInTheDocument()
  })

  it('lifts a pause with DELETE and takes the reply', async () => {
    const lifted = providersView()
    lifted.providers[1] = { ...lifted.providers[1]!, cooldownUntil: null, unavailableReason: null }
    const calls = mockFetch({ [GET]: { body: providersView() }, 'DELETE /settings/providers/free/cooldown': { body: lifted } })
    renderPage(<ProvidersCard />)
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    await userEvent.click(await screen.findByRole('button', { name: 'Lever la pause' }))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Lever la pause' })).not.toBeInTheDocument())
    expect(calls.some((call) => call.method === 'DELETE' && call.path === '/settings/providers/free/cooldown')).toBe(true)
  })

  it('edits rules: adds, conditions as chips, reorders', async () => {
    const calls = mockFetch({ [GET]: { body: providersView() }, [PUT]: { body: providersView() } })
    renderPage(<ProvidersCard />)
    await userEvent.click(await screen.findByRole('button', { name: 'Ajouter une règle' }))
    const rule = screen.getByRole('listitem', { name: 'Règle 2' })
    await userEvent.type(within(rule).getByLabelText('Nom de la règle 2'), 'quick')
    await userEvent.click(within(rule).getByRole('button', { name: 'low (Haiku)' }))
    await userEvent.selectOptions(within(rule).getByLabelText('Ajouter à Chaîne de la règle 2'), 'free')
    await userEvent.click(screen.getByRole('button', { name: 'Monter la règle 2' }))
    await userEvent.click(saveButton())
    await waitFor(() => expect(calls.some((call) => call.method === 'PUT')).toBe(true))
    const body = calls.find((call) => call.method === 'PUT')?.body as { routing: { rules: { name: string; when: unknown }[] } }
    expect(body.routing.rules.map((r) => r.name)).toEqual(['quick', 'decisions'])
    expect(body.routing.rules[0]?.when).toEqual({ tiers: ['low'] })
  })

  it('previews the routing of the saved configuration', async () => {
    const calls = mockFetch({
      [GET]: { body: providersView() },
      'POST /settings/providers/route-preview': {
        body: {
          rule: 'decisions',
          chain: ['claude', 'free'],
          availability: [{ provider: 'claude', available: true }, { provider: 'free', available: false, reason: 'en pause' }],
          chosen: 'claude',
          noneAvailable: false,
        },
      },
    })
    renderPage(<ProvidersCard />)
    expect(await screen.findByText(/configuration enregistrée/)).toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Rôle'), 'planner')
    await userEvent.click(screen.getByRole('button', { name: 'Tester' }))
    expect(await screen.findByText('Fournisseur choisi :')).toBeInTheDocument()
    expect(screen.getByText('en pause')).toBeInTheDocument()
    expect(screen.getByText('claude → free')).toBeInTheDocument()
    expect(calls.find((call) => call.method === 'POST')?.body).toEqual({ model: 'high', role: 'planner' })
  })

  it('says clearly when no provider is available', async () => {
    mockFetch({
      [GET]: { body: providersView() },
      'POST /settings/providers/route-preview': { body: { rule: null, chain: ['free'], availability: [{ provider: 'free', available: false, reason: 'pause' }], chosen: null, noneAvailable: true } },
    })
    renderPage(<ProvidersCard />)
    await userEvent.click(await screen.findByRole('button', { name: 'Tester' }))
    expect(await screen.findByText('Aucun fournisseur disponible pour cet appel.')).toBeInTheDocument()
  })
})
