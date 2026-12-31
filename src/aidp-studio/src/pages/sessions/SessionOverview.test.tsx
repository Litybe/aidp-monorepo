import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { SessionElement } from '../../api/generated/SessionElement'
import { ElementsSection, McpSection } from './SessionOverview'

vi.mock('../../api/queries', () => ({ useProjects: () => ({ data: [] }) }))
vi.mock('../../api/f1queries', () => ({ useAgentTools: () => ({}) }))
vi.mock('../../api/mcpServers', () => ({
  useSessionMcp: () => ({ data: { hub: true, deniedTools: {}, servers: [{ name: 'hub', transport: 'stdio', active: false, denied: false }] } }),
  useToggleSessionMcp: () => ({ isPending: false, isError: false }),
}))
vi.mock('@tanstack/react-router', () => ({ Link: () => null, useNavigate: () => vi.fn() }))
vi.mock('../../api/actions', () => ({ downloadAuthUrl: vi.fn(), sessionFileUrl: (id: string, path: string) => `/${id}/${path}` }))

describe('ElementsSection', () => {
  const elements = [
    { kind: 'image', name: 'shot.png', target: 'W:/x/shot.png' },
    { kind: 'file', name: 'notes.md', target: 'W:/x/notes.md' },
  ] as SessionElement[]
  it('filters live and offers quick actions (download for files and images)', () => {
    render(<ElementsSection elements={elements} onOpen={() => undefined} sessionId="s" />)
    expect(screen.getAllByRole('button', { name: 'Télécharger' })).toHaveLength(2)
    fireEvent.change(screen.getByPlaceholderText('Filtrer…'), { target: { value: 'NOTES' } })
    expect(screen.queryByText('shot.png')).toBeNull()
    expect(screen.getByText('notes.md')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Copier le chemin' })).toBeTruthy()
    expect(screen.getAllByRole('button', { name: 'Télécharger' })).toHaveLength(1)
  })
})

describe('McpSection', () => {
  it('says that a switched off hub leaves the servers direct', () => {
    render(<McpSection provider="claude" cwd="W:/x" projectId={undefined} sessionId="s" />)
    expect(screen.getByRole('switch', { name: 'hub pour cette session' })).toBeTruthy()
    expect(screen.getByText(/Hub coupé/)).toBeTruthy()
  })
})
