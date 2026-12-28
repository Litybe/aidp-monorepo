import { stepState } from '../../../test/steps'
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import type { FlowRun } from '../../../api/types'
import { mockApi, renderPage } from '../../../test/harness'
import IssuePage from '../IssuePage'

const flow: FlowRun = {
  key: 'GH-9',
  def: {
    id: 'game-test-art',
    version: 1,
    steps: [
      { id: 'test', phase: 'Test Unity' },
      { id: 'merge_approval', phase: 'Merge', kind: 'human', prompt: 'Merger la PR ?' },
    ],
  },
  status: 'waiting_human',
  current: 'merge_approval',
  steps: { test: stepState({ status: 'done' }), merge_approval: stepState({ status: 'waiting_human' }) },
  sessions: { 'review:0:start_pipeline': 'run-b', 'produce:0:start_pipeline': 'run-a', 'test:0:start_pipeline': 'run-c' },
  pr: { number: 7, repository: 'Litybe/PixelHood' },
}

const BODY = `## Critères d'acceptation
- [ ] **CA-1** — le canevas fait 24x24
- [ ] **CA-2** — pas de tag
- [ ] **CA-3** — import Unity
- [ ] **CA-4** — aucun résultat
`

const ticket = (route: string) => ({
  body: { ticket: { key: 'GH-9', summary: 'Cadre du menu', status: 'in-review', githubNumber: 9, route }, body: BODY },
})

const SHA = 'abcdef1234567890'
const PR = { body: { number: 7, repo: 'Litybe/PixelHood', head: { ref: 'feat/GH-9', sha: SHA }, state: 'open' } }

const art = {
  'GET /tickets/GH-9': ticket('art'),
  'GET /flows/GH-9': { body: flow },
  'GET /tickets/GH-9/pr': PR,
  'GET /prs/files?repo=Litybe%2FPixelHood&number=7': {
    body: {
      files: [
        { filename: 'Assets/Sprites/UI/Pause/pause_frame.png', status: 'added', additions: 0, deletions: 0, patch: null, previousFilename: null, sha: 'x', tooLarge: true },
        { filename: 'Assets/Sprites/UI/Pause/pause_frame.aseprite', status: 'added', additions: 0, deletions: 0, patch: null, previousFilename: null, sha: 'y', tooLarge: true },
      ],
      hasMore: false,
      page: 1,
      perPage: 100,
    },
  },
  'GET /runs/run-a/files': { body: [{ path: 'verify/findings.json', size: 10, kind: 'json', stage: 'verify' }, { path: 'brief/brief.json', size: 10, kind: 'json', stage: 'brief' }] },
  'GET /runs/run-b/files': { body: [{ path: 'review/findings.json', size: 10, kind: 'json', stage: 'review' }] },
  'GET /runs/run-c/files': { body: [{ path: 'test/playtest.json', size: 10, kind: 'json', stage: 'test' }] },
  'GET /runs/run-a/files/verify/findings.json': {
    text: JSON.stringify({ criteria: [{ id: 'CA-1', status: 'fail', proof: 'ancien: 23x23' }, { id: 'CA-2', status: 'ok', proof: 'tag_list vide' }] }),
  },
  'GET /runs/run-b/files/review/findings.json': {
    text: '\uFEFF' + JSON.stringify({ criteria: [{ id: 'CA-1', status: '✅', proof: 'sprite_inspect 24x24' }, { id: 'CA-3', status: '🧪', proof: 'reporté' }] }),
  },
  'GET /runs/run-c/files/test/playtest.json': { text: JSON.stringify({ scenarios: [{ id: 'issue-9-ca3', criterion: 'CA-3', result: 'pass', asserts: ['ppu = 16'] }] }) },
}

const BLOB = 'https://github.com/Litybe/PixelHood/blob/playtest-media/pr-7'
const DETAIL = {
  body: {
    status: {
      head: { ref: 'feat/GH-9', sha: SHA },
      gate: { ok: false, reason: 'the CI checks failed', items: [{ id: 'open', ok: true }, { id: 'checks', ok: false, reason: 'the CI checks failed' }] },
      degraded: ['rules'],
      checks: { verdict: 'failed', runs: [{ name: 'Unity .meta', status: 'COMPLETED', conclusion: 'FAILURE', url: 'https://github.com/Litybe/PixelHood/actions/runs/1' }] },
    },
    description: `## Ce qui change\nLe cadre.\n\n## Images\nLe tag :\n![a](${BLOB}/issue-9-ca2.gif?raw=true)\nUn autre ticket :\n![b](${BLOB}/issue-3-ca1.gif?raw=true)\n## Exemple\n\`\`\`\n![dans le code](https://example.com/x.png)\n\`\`\`\n`,
    commits: [{ sha: SHA, authoredDate: '2026-12-02T00:00:00Z' }],
    comments: [
      { author: 'x', createdAt: '2026-12-01T00:00:00Z', points: [{ body: '<!-- unity-test round=1 -->' }, { body: '## Test Unity : passed' }] },
      { author: 'x', createdAt: '2026-12-03T00:00:00Z', points: [{ body: '<!-- aidp:merge-review head=0000000fff -->' }, { body: '## Revue de merge : done' }] },
    ],
    reviews: [{ author: 'x', state: 'DISMISSED', commitSha: SHA, submittedAt: '2026-12-04T00:00:00Z', points: [{ body: '<!-- aidp:merge-review -->\n## Revue annulée' }] }],
  },
}

const render9 = () => renderPage(IssuePage, { pattern: '/issue/$key', url: '/issue/GH-9' })

describe('merge overview', () => {
  it('shows the criteria with their result and tests, then the final image and the files of the PR', async () => {
    mockApi({ ...art, 'GET /prs/detail?repo=Litybe%2FPixelHood&number=7': DETAIL })
    render9()
    const overview = await screen.findByTestId('merge-overview')
    expect(screen.getByRole('button', { name: 'Approuver' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Rejeter' })).toBeInTheDocument()

    const images = await within(overview).findAllByRole('img', { name: /pause_frame\.png/ })
    const raw = `https://raw.githubusercontent.com/Litybe/PixelHood/${SHA}/Assets/Sprites/UI/Pause/pause_frame.png`
    expect(images[0]).toHaveAttribute('src', `/api/github/asset?url=${encodeURIComponent(raw)}`)
    expect(images[0]).toHaveStyle({ imageRendering: 'pixelated' })
    expect(within(overview).queryByRole('img', { name: /aseprite/ })).toBeNull()

    const table = await within(overview).findByRole('table', { name: "Critères d'acceptation" })
    await waitFor(() => expect(within(table).getByText('sprite_inspect 24x24')).toBeInTheDocument())
    const row = (id: string) => within(table).getAllByRole('row').find((r) => within(r).queryByText(id))!
    expect(row('CA-1')).toHaveTextContent('réussi')
    expect(row('CA-2')).toHaveTextContent('réussi')
    expect(row('CA-3')).toHaveTextContent('réussi')
    const tests = within(table).getByRole('list', { name: 'Tests de CA-3' })
    expect(tests).toHaveTextContent('issue-9-ca3')
    expect(tests).toHaveTextContent('ppu = 16')
    expect(tests).toHaveTextContent('réussi')
    expect(row('CA-4')).toHaveTextContent('non vérifié')
    expect(row('CA-4')).not.toHaveTextContent('réussi')
    const proxied = (name: string) => `/api/github/asset?url=${encodeURIComponent(`https://raw.githubusercontent.com/Litybe/PixelHood/playtest-media/pr-7/${name}`)}`
    expect(await within(row('CA-2')).findByRole('img', { name: 'Le tag' })).toHaveAttribute('src', proxied('issue-9-ca2.gif'))
    expect(within(overview).getByRole('img', { name: 'Un autre ticket' })).toHaveAttribute('src', proxied('issue-3-ca1.gif'))
    expect(within(overview).getByRole('list', { name: 'Résultats de la CI' })).toHaveTextContent('Unity .metafailure')
    expect(within(overview).getByRole('list', { name: 'Conditions de merge' })).toHaveTextContent('the CI checks failed')
    expect(within(overview).getByText('Test Unity : passed', { selector: 'summary span' }).closest('summary')).toHaveTextContent('publié avant le dernier commit')
    expect(within(overview).getByText('Revue de merge : done', { selector: 'summary span' }).closest('summary')).toHaveTextContent('porte sur 0000000')
    expect(within(overview).getByRole('alert')).toHaveTextContent('les règles de merge')
    expect(within(overview).queryByText('Revue annulée')).toBeNull()
    expect(within(overview).queryByRole('img', { name: 'dans le code' })).toBeNull()
    const titles = within(overview).getAllByRole('heading', { level: 2 }).map((title) => title.firstChild?.textContent)
    expect(titles.filter((title) => ['Verdict', "Critères d'acceptation", 'Autres images de la PR', 'Description de la PR', 'Résultat final', 'Fichiers modifiés'].includes(title ?? ''))).toEqual([
      'Verdict',
      "Critères d'acceptation",
      'Autres images de la PR',
      'Description de la PR',
      'Résultat final',
      'Fichiers modifiés',
    ])
  })

  it('shows the code of the PR for a code ticket: counts, small diff open, big one folded and loaded on demand', async () => {
    const calls = mockApi({
      ...art,
      'GET /tickets/GH-9': ticket('code'),
      'GET /prs/files?repo=Litybe%2FPixelHood&number=7': {
        body: {
          files: [
            { filename: 'Assets/Scripts/A.cs', status: 'modified', additions: 1, deletions: 1, patch: '@@ -1,2 +1,2 @@\n keep\n-old line\n+new line', previousFilename: null, sha: 'x', tooLarge: false },
            { filename: 'Assets/Scripts/Big.cs', status: 'modified', additions: 300, deletions: 0, patch: null, previousFilename: null, sha: 'y', tooLarge: true },
          ],
          hasMore: false,
          page: 1,
          perPage: 100,
        },
      },
      'GET /prs/file-diff?repo=Litybe%2FPixelHood&number=7&path=Assets%2FScripts%2FBig.cs': { body: { path: 'Assets/Scripts/Big.cs', diff: '@@ -0,0 +1 @@\n+gros fichier' } },
    })
    render9()
    expect(await screen.findByText('+new line')).toBeInTheDocument()
    expect(screen.getByText('-old line')).toBeInTheDocument()
    expect(screen.getByText(/2 fichiers/)).toBeInTheDocument()
    expect(screen.queryByText('+gros fichier')).toBeNull()
    expect(calls.some((c) => c.path.includes('file-diff'))).toBe(false)
    fireEvent.click(screen.getByText('Assets/Scripts/Big.cs'))
    expect(await screen.findByText('+gros fichier')).toBeInTheDocument()
  })

  const otherGate: FlowRun = { ...flow, def: { ...flow.def, steps: [{ id: 'merge_gate', kind: 'human' }] }, current: 'merge_gate', steps: { merge_gate: stepState({ status: 'waiting_human' }) } }

  it('keeps the old page for a ticket that does not wait for a merge', async () => {
    const running = ticket('art')
    running.body.ticket.status = 'in-progress'
    mockApi({ ...art, 'GET /tickets/GH-9': running, 'GET /flows/GH-9': { body: otherGate } })
    render9()
    expect(await screen.findByRole('button', { name: 'Approuver' })).toBeInTheDocument()
    expect(screen.queryByTestId('merge-overview')).toBeNull()
    expect(screen.getByRole('tab', { name: 'Résumé' })).toHaveAttribute('aria-selected', 'true')
    expect(screen.getByRole('tab', { name: 'Artefacts' })).toBeInTheDocument()
  })

  it('shows the overview and its gate for any ticket of the merge column', async () => {
    mockApi({ ...art, 'GET /flows/GH-9': { body: otherGate } })
    render9()
    expect(await screen.findByTestId('merge-overview')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Approuver' })).toBeInTheDocument()
  })
})
