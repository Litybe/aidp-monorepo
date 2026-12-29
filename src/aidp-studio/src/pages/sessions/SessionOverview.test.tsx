import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { SessionElement } from '../../api/generated/SessionElement'
import { ElementsSection } from './SessionOverview'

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
