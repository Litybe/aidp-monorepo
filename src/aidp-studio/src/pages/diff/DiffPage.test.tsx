import { fireEvent, screen, waitFor } from '@testing-library/react'
import { mockApi, renderPage, type RecordedCall } from '../../test/harness'
import DiffPage from './DiffPage'

const posts = (calls: readonly RecordedCall[]) => calls.filter((c) => c.method === 'POST')

const SAMPLE_DIFF = {
  title: 'Saut mural du héros',
  branch: 'feat/412-wall-jump',
  baseBranch: 'main',
  repo: 'Litybe/PixelHood',
  number: 91,
  headSha: 'abc123',
  state: 'open',
  commitSha: 'a41f7c2',
  commitMessage: 'Fenêtre de grâce du saut mural',
  insertions: 2,
  deletions: 1,
  hasMore: false,
  files: [
    {
      path: 'Assets/Scripts/WallJump.cs',
      previousPath: null,
      status: 'modified',
      additions: 2,
      deletions: 1,
      viewed: false,
      binary: false,
      tooLarge: false,
      hunks: [
        {
          header: '@@ -12,2 +12,3 @@ public class WallJump',
          oldStart: 12,
          oldCount: 2,
          newStart: 12,
          newCount: 3,
          lines: [
            { kind: 'context', oldLine: 12, newLine: 12, text: 'float speed = 11f;' },
            { kind: 'del', oldLine: 13, newLine: null, text: 'float lastContact;' },
            { kind: 'add', oldLine: null, newLine: 13, text: 'float coyoteTime = 0.1f;' },
          ],
        },
      ],
    },
  ],
}

describe('DiffPage', () => {
  it('renders structured diff and submits an inline comment only on explicit click', async () => {
    const calls = mockApi({
      'GET /prs/diff?repo=Litybe%2FPixelHood&number=91': { body: SAMPLE_DIFF },
      'GET /prs/detail?repo=Litybe%2FPixelHood&number=91': { body: { reviewThreads: [] } },
      'POST /prs/review-comments': { body: { id: 77, url: 'https://github.com/Litybe/PixelHood/pull/91#discussion_r77' } },
    })

    renderPage(DiffPage, { pattern: '/diff', url: '/diff?repo=Litybe%2FPixelHood&number=91' })

    expect(await screen.findByText('Saut mural du héros')).toBeInTheDocument()
    expect(screen.getByText('float coyoteTime = 0.1f;')).toBeInTheDocument()
    expect(posts(calls)).toHaveLength(0)

    fireEvent.click(screen.getByText('float coyoteTime = 0.1f;'))
    const input = await screen.findByPlaceholderText('Écrire un commentaire sur cette ligne…')
    fireEvent.change(input, { target: { value: 'Utiliser Time.fixedDeltaTime' } })
    expect(posts(calls)).toHaveLength(0)

    fireEvent.click(screen.getByRole('button', { name: 'Commenter' }))
    await waitFor(() =>
      expect(posts(calls)).toContainEqual({
        method: 'POST',
        path: '/prs/review-comments',
        body: {
          repo: 'Litybe/PixelHood',
          number: 91,
          path: 'Assets/Scripts/WallJump.cs',
          line: 13,
          side: 'RIGHT',
          body: 'Utiliser Time.fixedDeltaTime',
        },
      }),
    )
  })

  it('opens inline composer on a LEFT deleted line in split view', async () => {
    mockApi({
      'GET /prs/diff?repo=Litybe%2FPixelHood&number=91': { body: SAMPLE_DIFF },
      'GET /prs/detail?repo=Litybe%2FPixelHood&number=91': { body: { reviewThreads: [] } },
    })

    renderPage(DiffPage, { pattern: '/diff', url: '/diff?repo=Litybe%2FPixelHood&number=91' })
    await screen.findByText('Saut mural du héros')
    fireEvent.click(screen.getByRole('button', { name: 'Côte à côte' }))
    fireEvent.click(screen.getByText('float lastContact;'))
    expect(await screen.findByLabelText('Commentaire sur le diff')).toBeInTheDocument()
  })

  it('shows the run captures of the ticket in a « Captures » section, closed by default', async () => {
    mockApi({
      'GET /prs/diff?repo=Litybe%2FPixelHood&number=91': { body: SAMPLE_DIFF },
      'GET /prs/detail?repo=Litybe%2FPixelHood&number=91': { body: { reviewThreads: [] } },
      'GET /tickets/GH-91/pr': { body: { number: 91, url: 'https://github.com/Litybe/PixelHood/pull/91' } },
      'GET /flows/GH-91': { body: { key: 'GH-91', sessions: { 'test:1:t': 'run-a' } } },
      'GET /runs/run-a/files': { body: [{ path: 'test/jump.gif', size: 90, kind: 'gif' }, { path: 'plan.md', size: 3, kind: 'md' }] },
    })

    renderPage(DiffPage, { pattern: '/diff', url: '/diff?key=GH-91' })
    const toggle = await screen.findByRole('button', { name: /Captures/ })
    expect(screen.queryByRole('img', { name: /Capture :/ })).toBeNull()
    fireEvent.click(toggle)
    expect(await screen.findByRole('img', { name: 'Capture : test/jump.gif' })).toHaveAttribute('src', '/api/runs/run-a/files/test/jump.gif')
  })
})
