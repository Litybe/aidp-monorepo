import { fireEvent, screen, waitFor } from '@testing-library/react'
import { mockApi, renderPage } from '../../test/harness'
import NewConversationDialog from './NewConversationDialog'

const base = {
  'GET /projects': { body: [{ id: 'p1', name: 'Pixelhood', path: 'C:/p', runsCount: 0 }] },
  'GET /settings/providers': { body: { default: 'claude', providers: [] } },
}

const fill = async () => {
  renderPage(() => <NewConversationDialog onClose={() => {}} />, { pattern: '/sessions', url: '/sessions' })
  const select = (await screen.findByText('Projet')).parentElement?.querySelector('select') as HTMLSelectElement
  await screen.findByRole('option', { name: 'Pixelhood' })
  fireEvent.change(select, { target: { value: 'p1' } })
  fireEvent.change(screen.getByLabelText('Premier message'), { target: { value: 'Salut' } })
  fireEvent.click(screen.getByLabelText('Nouveau worktree'))
  fireEvent.change(screen.getByLabelText('Branche du worktree'), { target: { value: 'session/x' } })
  fireEvent.click(screen.getByRole('button', { name: 'Démarrer' }))
}

describe('NewConversationDialog worktree', () => {
  it('creates the worktree, then starts the session in its path', async () => {
    const calls = mockApi({
      ...base,
      'POST /worktrees/create': { body: { path: 'C:/p/.aidp/branch-worktrees/session-x', branch: 'session/x' } },
      'POST /sessions': { body: { id: 's9', status: 'running' } },
    })
    await fill()
    await waitFor(() => expect(calls.some((call) => call.path === '/sessions')).toBe(true))
    const posts = calls.filter((call) => call.method === 'POST')
    expect(posts.map((call) => call.path)).toEqual(['/worktrees/create', '/sessions'])
    expect(posts[0]?.body).toEqual({ path: 'C:/p', branch: 'session/x' })
    expect(posts[1]?.body).toMatchObject({ workspace: { kind: 'path', path: 'C:/p/.aidp/branch-worktrees/session-x' } })
  })

  it('shows a worktree error and does not start the session', async () => {
    const calls = mockApi({ ...base, 'POST /worktrees/create': { status: 400, body: { error: 'invalid branch name: session/x' } } })
    await fill()
    expect(await screen.findByRole('alert')).toHaveTextContent('invalid branch name')
    expect(calls.some((call) => call.path === '/sessions')).toBe(false)
  })
})
