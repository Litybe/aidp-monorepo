import { fireEvent, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { AgentTools } from '../../api/generated/AgentTools'
import { mockApi, renderPage } from '../../test/harness'
import { readComposerDraft } from '../unity/unityConsole'
import AtelierPage from './AtelierPage'

const tools: AgentTools = {
  mcpServers: [
    { name: 'sprites', transport: 'stdio', target: 'node s.mjs', agents: [{ agent: 'hermes', state: 'active' }], tools: ['draw'] },
    { name: 'control', transport: 'stdio', target: 'aidp mcp', agents: [{ agent: 'claude', state: 'toFix', reason: 'non approuvé' }] },
  ],
  skills: [{ name: 'ponytail', description: 'Lazy', agents: ['claude'] }],
  commands: [],
}
const routes = {
  'GET /projects': { body: [{ id: 'p', name: 'P', path: 'W:/p', runsCount: 0 }] },
  'GET /agent-tools?cwd=W%3A%2Fp': { body: tools },
  'GET /automations': { body: [{ id: 'a1', name: 'nightly', enabled: true, trigger: { kind: 'every', minutes: 5 }, action: { kind: 'none' }, runCount: 0, nextRunAt: null }] },
  'GET /hermes/cron': { body: [{ id: 'c1', name: 'watchdog', schedule: 'every 20m', enabled: true, state: 'scheduled', nextRunAt: null, lastRunAt: null, lastStatus: null }] },
}
const show = (search = '') => renderPage(AtelierPage, { pattern: '/atelier', url: `/atelier${search}` })

afterEach(() => vi.restoreAllMocks())

describe('AtelierPage', () => {
  it('lists the servers of the selected project, filtered by the agent of the URL', async () => {
    mockApi(routes)
    show('?agent=claude')
    expect(await screen.findByText('control')).toBeInTheDocument()
    expect(screen.queryByText('sprites')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Tous les agents' }))
    expect(await screen.findByText('sprites')).toBeInTheDocument()
  })

  it('opens a new conversation prefilled with the skill', async () => {
    mockApi(routes)
    show('?tab=skills')
    fireEvent.click(await screen.findByRole('button', { name: 'Utiliser ponytail' }))
    expect(readComposerDraft('new')).toBe('/ponytail ')
  })

  it('pauses a Hermes job, which has no other action', async () => {
    const calls = mockApi({ ...routes, 'PUT /hermes/cron/c1': { body: {} } })
    show('?tab=tasks')
    fireEvent.click(await screen.findByRole('switch', { name: 'Mettre en pause watchdog' }))
    await waitFor(() => expect(calls.find((call) => call.method === 'PUT')?.body).toEqual({ enabled: false }))
    expect(screen.queryByRole('button', { name: 'Actions pour watchdog' })).toBeNull()
  })

  it('deletes an automation only once confirmed', async () => {
    const calls = mockApi({ ...routes, 'DELETE /automations/a1': { body: {} } })
    const confirm = vi.spyOn(window, 'confirm').mockReturnValueOnce(false).mockReturnValue(true)
    show('?tab=tasks')
    const remove = async () => {
      fireEvent.click(await screen.findByRole('button', { name: 'Actions pour nightly' }))
      fireEvent.click(await screen.findByRole('menuitem', { name: 'Supprimer' }))
    }
    await remove()
    expect(calls.some((call) => call.method === 'DELETE')).toBe(false)
    await remove()
    await waitFor(() => expect(calls.some((call) => call.method === 'DELETE')).toBe(true))
    expect(confirm).toHaveBeenCalledTimes(2)
  })

  it('says that a read failed instead of showing an empty list', async () => {
    mockApi({ ...routes, 'GET /automations': { body: [] }, 'GET /hermes/cron': { status: 500, body: { error: 'cassé' } } })
    show('?tab=tasks')
    expect(await screen.findByRole('alert')).toHaveTextContent('Crons Hermes illisibles : cassé')
    expect(screen.queryByText('Aucune tâche planifiée.')).toBeNull()
  })

  it('switches a default server, and puts the switch back when the write fails', async () => {
    const hub = { servers: [{ name: 'sprites', transport: 'stdio', active: false, denied: false }], deniedTools: {}, hub: false }
    const calls = mockApi({ ...routes, 'GET /mcp-hub': { body: hub }, 'PUT /mcp-hub': { status: 500, body: { error: 'disque plein' } } })
    show()
    const toggle = await screen.findByRole('switch', { name: 'sprites actif par défaut' })
    fireEvent.click(toggle)
    expect(await screen.findByRole('alert')).toHaveTextContent('disque plein')
    expect(toggle).not.toBeChecked()
    expect(calls.find((call) => call.method === 'PUT')?.body).toEqual({ enabled: ['sprites'] })
  })

  it('shows a saving override on the folded row too', async () => {
    const row = { kind: 'flow', id: 'art-goal', rules: ['pixellab'], declared: [], override: null, effective: ['pixellab'], denied: [] }
    mockApi({ ...routes, 'GET /mcp-hub/workflows': { body: { workflows: [row] } }, 'PUT /mcp-hub/workflows/flow/art-goal': { pending: true } })
    show()
    const opener = await screen.findByRole('button', { name: /art-goal/ })
    fireEvent.click(opener)
    fireEvent.click(screen.getByRole('switch', { name: 'pixellab pour art-goal' }))
    fireEvent.click(opener)
    expect(await screen.findByText('aucun (surcharge)')).toBeInTheDocument()
    expect(screen.queryByText('pixellab · règle')).toBeNull()
  })

  it('shows where the servers of a workflow come from, forbids some, and overrides or resets', async () => {
    const row = { kind: 'flow', id: 'art-goal', rules: ['pixellab'], declared: ['aseprite'], override: null, effective: ['aseprite', 'pixellab'], denied: ['unity-mcp'] }
    const calls = mockApi({
      ...routes,
      'GET /mcp-hub/workflows': { body: { workflows: [row] } },
      'PUT /mcp-hub/workflows/flow/art-goal': (call) => {
        const { enabled } = call.body as { enabled: string[] | null }
        return { body: { ...row, override: enabled, effective: enabled ?? row.effective } }
      },
    })
    show()
    expect(await screen.findByText('pixellab · règle')).toBeInTheDocument()
    expect(screen.getByText('aseprite · YAML')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /art-goal/ }))
    expect(screen.getByRole('switch', { name: 'unity-mcp pour art-goal' })).toBeDisabled()
    fireEvent.click(screen.getByRole('switch', { name: 'aseprite pour art-goal' }))
    expect(await screen.findByText('pixellab · surcharge')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Rétablir art-goal' }))
    expect(await screen.findByText('aseprite · YAML')).toBeInTheDocument()
    expect(calls.filter((call) => call.method === 'PUT').map((call) => call.body)).toEqual([{ enabled: ['pixellab'] }, { enabled: null }])
  })
})
