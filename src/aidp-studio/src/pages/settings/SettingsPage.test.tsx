import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { mockApi, renderPage } from '../../test/harness'
import { cleanModels } from './ModelsForm'
import { toRule } from './RoutingForm'
import SettingsPage from './SettingsPage'

const ROUTING = {
  defaults: { track: 'standard' },
  rules: [
    { match: { labels: ['aidp:art', 'pixel:*'], keywords: ['sprite'], component: 'ui' }, service: 'pixelhood-art' },
    { match: { label: 'bug' }, service: 'pixelhood-code' },
  ],
  repos: {
    'pixelhood-art': { route: 'art', flow: 'game-art' },
    'pixelhood-code': { route: 'code', flow: 'game-code', track: 'bug' },
  },
}

const MODELS = {
  models: { code: { review: 'medium' }, doc: { custom_stage: 'low' } },
  routes: ['code', 'art', 'map', 'doc', 'audio'],
  stages: ['prepare', 'plan', 'review', 'report'],
  tiers: ['low', 'medium', 'high', 'fabulous'],
}

const SAVED = { reloadRequired: false, changed: true }

const open = (section: string) => renderPage(SettingsPage, { pattern: '/settings', url: `/settings?section=${section}` })
const save = () => screen.getByRole('button', { name: 'Enregistrer' })

afterEach(() => vi.restoreAllMocks())

describe('Réglages', () => {
  it('drops empty model choices', () => {
    expect(cleanModels({ code: { plan: 'high', test: '' }, art: { brief: '' } })).toEqual({ code: { plan: 'high' } })
  })

  it('writes the list criteria only when they hold something and keeps the others', () => {
    const draft = { labels: [' a', 'b ', ''], keywords: [], service: ' svc ', others: { component: 'ui' } }
    expect(toRule(draft)).toEqual({ match: { component: 'ui', labels: ['a', 'b'] }, service: 'svc' })
  })

  it('shows « bientôt disponible » on 404 without breaking the page', async () => {
    mockApi({})
    open('avance')
    await waitFor(() => expect(screen.getAllByTestId('coming-soon').length).toBeGreaterThanOrEqual(3))
    expect(screen.getByRole('heading', { name: 'Réglages' })).toBeInTheDocument()
  })

  it('shows field-by-field 400 errors of the routing and sends the daemon shape on save', async () => {
    const calls = mockApi({
      'GET /settings/routing': { body: ROUTING },
      'PUT /settings/routing': (call) => {
        const sent = call.body as { rules: { service: string }[] }
        return sent.rules[1]?.service === 'pixelhood-art'
          ? {
              status: 400,
              body: { error: 'invalid settings', code: 'bad_request', errors: [{ path: 'rules[1].service', message: 'cible inconnue' }, { path: 'repos.pixelhood-art.flow', message: 'flow vide' }] },
            }
          : { body: { ...sent, ...SAVED } }
      },
      'GET /dispatcher': { body: { slots: { used: 2, max: 5 } } },
      'GET /catalog/flows': { body: [{ id: 'game-code', name: 'Game code' }, { id: 'game-map', name: 'Game map' }] },
      'GET /catalog/templates': { body: [{ id: 'dev-unity', stageCount: 6 }] },
    })
    open('routage')
    const labels = await screen.findByRole('group', { name: 'Labels 1' })
    expect(within(labels).getByText('aidp:art')).toBeInTheDocument()
    expect(within(labels).getByText('pixel:*')).toBeInTheDocument()
    expect(screen.getByText(/component: ui/)).toBeInTheDocument()
    expect(within(screen.getByRole('group', { name: 'Labels 2' })).getByText('bug')).toBeInTheDocument()
    const service = screen.getByLabelText('Service 2')
    await userEvent.selectOptions(service, 'pixelhood-art')
    await userEvent.click(save())
    expect(await screen.findByText('cible inconnue')).toBeInTheDocument()
    expect(screen.getByText('flow vide')).toBeInTheDocument()
    await userEvent.selectOptions(service, 'pixelhood-code')
    await userEvent.selectOptions(screen.getByLabelText('pixelhood-code track'), 'quick')
    await userEvent.click(save())
    expect(await screen.findByText('Enregistré.')).toBeInTheDocument()
    const put = calls.filter((call) => call.method === 'PUT').at(-1)
    expect(put?.body).toEqual({
      defaults: { track: 'standard' },
      rules: [
        { match: { component: 'ui', labels: ['aidp:art', 'pixel:*'], keywords: ['sprite'] }, service: 'pixelhood-art' },
        { match: { labels: ['bug'] }, service: 'pixelhood-code' },
      ],
      repos: {
        'pixelhood-art': { route: 'art', flow: 'game-art' },
        'pixelhood-code': { route: 'code', flow: 'game-code', track: 'quick' },
      },
    })
  })

  it('shows slots and catalogs in Avancé', async () => {
    mockApi({
      'GET /dispatcher': { body: { slots: { used: 2, max: 5 } } },
      'GET /catalog/flows': { body: [{ id: 'game-code', name: 'Game code' }] },
      'GET /catalog/templates': { body: [{ id: 'dev-unity', stageCount: 6 }] },
    })
    open('avance')
    expect(await screen.findByText('2 utilisés sur 5')).toBeInTheDocument()
    expect(await screen.findByText('Game code')).toBeInTheDocument()
    expect(within(screen.getByRole('region', { name: 'Catalogues' })).getByText(/dev-unity/)).toBeInTheDocument()
  })

  it('adds all known flows as targets with their route rule', async () => {
    const calls = mockApi({
      'GET /settings/routing': { body: { defaults: {}, rules: [], repos: {} } },
      'PUT /settings/routing': (call) => ({ body: { ...(call.body as object), ...SAVED } }),
      'GET /catalog/flows': { body: [{ id: 'game-code' }, { id: 'game-map' }, { id: 'misc' }] },
      'GET /catalog/templates': { body: [{ id: 'dev-unity' }] },
    })
    open('routage')
    await userEvent.click(await screen.findByRole('button', { name: /Ajouter tous les flows connus \(3\)/ }))
    await userEvent.selectOptions(screen.getByLabelText('game-code template'), 'dev-unity')
    await userEvent.click(save())
    expect(await screen.findByText('Enregistré.')).toBeInTheDocument()
    expect(calls.filter((call) => call.method === 'PUT').at(-1)?.body).toEqual({
      defaults: {},
      rules: [
        { match: { labels: ['aidp:code'] }, service: 'game-code' },
        { match: { labels: ['aidp:map'] }, service: 'game-map' },
      ],
      repos: { 'game-code': { flow: 'game-code', route: 'code', template: 'dev-unity' }, 'game-map': { flow: 'game-map', route: 'map' }, misc: { flow: 'misc' } },
    })
  })

  it('edits the raw routing JSON in Avancé and refuses invalid JSON', async () => {
    const calls = mockApi({
      'GET /settings/routing': { body: ROUTING },
      'PUT /settings/routing': (call) => ({ body: { ...(call.body as object), ...SAVED } }),
    })
    open('avance')
    const area = (await screen.findByLabelText('Routage JSON', { selector: 'textarea' })) as HTMLTextAreaElement
    expect(area.value).toContain('pixelhood-art')
    fireEvent.change(area, { target: { value: '{ nope' } })
    expect(await screen.findByRole('alert')).toHaveTextContent('JSON invalide')
    expect(save()).toBeDisabled()
    fireEvent.change(area, { target: { value: JSON.stringify({ defaults: {}, rules: [], repos: {} }) } })
    await userEvent.click(save())
    await waitFor(() => expect(calls.find((call) => call.method === 'PUT')?.body).toEqual({ defaults: {}, rules: [], repos: {} }))
  })

  it('edits rule labels and keywords as chips, with free text', async () => {
    const calls = mockApi({
      'GET /settings/routing': { body: ROUTING },
      'PUT /settings/routing': (call) => ({ body: { ...(call.body as object), ...SAVED } }),
    })
    open('routage')
    const labels = await screen.findByRole('group', { name: 'Labels 2' })
    await userEvent.click(within(labels).getByRole('button', { name: 'Retirer bug (Labels 2)' }))
    await userEvent.type(within(labels).getByLabelText('Ajouter (Labels 2)'), 'urgent{Enter}')
    await userEvent.type(within(screen.getByRole('group', { name: 'Mots-clés 2' })).getByLabelText('Ajouter (Mots-clés 2)'), 'crash{Enter}')
    await userEvent.click(save())
    await waitFor(() => expect(calls.some((call) => call.method === 'PUT')).toBe(true))
    const body = calls.find((call) => call.method === 'PUT')?.body as { rules: { match: unknown }[] }
    expect(body.rules[1]?.match).toEqual({ labels: ['urgent'], keywords: ['crash'] })
  })

  it('saves the model policy under the models key, with the stages and tiers of the daemon', async () => {
    const calls = mockApi({
      'GET /settings/models': { body: MODELS },
      'PUT /settings/models': (call) => ({ body: { ...MODELS, models: (call.body as { models: object }).models, ...SAVED } }),
      'GET /usage': { body: { groupBy: 'stage', totals: {}, buckets: [{ key: 'review', totalTokens: 3000, sessions: 3 }] } },
    })
    open('modeles')
    const select = await screen.findByLabelText('art report')
    expect(screen.getByLabelText('doc custom_stage')).toHaveValue('low')
    expect(within(select).getByRole('option', { name: 'fabulous (Fable)' })).toBeInTheDocument()
    await userEvent.selectOptions(select, 'low')
    await userEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(await screen.findByText('Enregistré.')).toBeInTheDocument()
    expect(calls.filter((call) => call.method === 'PUT').at(-1)?.body).toEqual({
      models: { code: { review: 'medium' }, doc: { custom_stage: 'low' }, art: { report: 'low' } },
    })
  })

  it('shows the daemon error of one model cell', async () => {
    mockApi({
      'GET /settings/models': { body: MODELS },
      'PUT /settings/models': { status: 400, body: { error: 'invalid settings', errors: [{ path: 'models.code.review', message: 'palier inconnu' }] } },
    })
    open('modeles')
    await userEvent.selectOptions(await screen.findByLabelText('art report'), 'low')
    await userEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    expect(await screen.findByText('palier inconnu')).toBeInTheDocument()
  })
})

import { inferRoute } from './RoutingForm'

it('infers the audio route from a game-audio flow', () => {
  expect(inferRoute('game-audio')).toBe('audio')
})
