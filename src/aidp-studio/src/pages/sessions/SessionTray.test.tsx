import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { SessionGit } from '../../api/generated/SessionGit'
import { SessionTray } from './SessionTray'

const git = { branch: 'opti-front', isWorktree: true, worktreeRoot: 'W:/wt/opti-front', ci: null, pr: null } satisfies SessionGit
const files = [
  { path: 'a.ts', status: 'M', insertions: 10, deletions: 2 },
  { path: 'b.ts', status: 'A', insertions: 5 },
]
const rows = [{ id: 't1', label: 'code', state: 'running', transcript: null, result: null, startedAt: null, activity: null, model: null }] as const

describe('SessionTray', () => {
  it('shows branch, worktree path and the diff size', () => {
    render(<SessionTray git={git} cwd={undefined} files={files} subagents={[]} background={[]} sessionId="s1" now={0} />)
    expect(screen.getByText('opti-front')).toBeInTheDocument()
    expect(screen.getByText('W:/wt/opti-front')).toBeInTheDocument()
    expect(screen.getByLabelText('15 ajouts, 2 suppressions')).toHaveTextContent('+15 −2')
  })

  it('folds the sub-agent and background rows away', () => {
    render(<SessionTray git={git} cwd={undefined} files={[]} subagents={rows} background={[{ id: 'b1', label: 'vitest' }]} sessionId="s1" now={0} />)
    expect(screen.getByLabelText('Sous-agents')).toBeInTheDocument()
    expect(screen.getByLabelText('Arrière-plan')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Replier le bandeau' }))
    expect(screen.queryByLabelText('Sous-agents')).toBeNull()
    expect(screen.getByText('opti-front')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Déplier le bandeau' }))
    expect(screen.getByLabelText('Arrière-plan')).toBeInTheDocument()
  })

  it('renders nothing without git or work', () => {
    const { container } = render(<SessionTray git={undefined} cwd={undefined} files={[]} subagents={[]} background={[]} sessionId="s1" now={0} />)
    expect(container).toBeEmptyDOMElement()
  })
})
