import { fireEvent, screen, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { mockFetch, renderPage } from '../../test/render'
import { Markdown, SessionIdContext } from '../issue/markdown'
import { SessionCwdContext } from './UnityChatCard'

vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, search, children, onClick }: { to: string; search?: Record<string, string>; children: ReactNode; onClick?: () => void }) => (
    <a
      href={`${to}?${new URLSearchParams(search).toString()}`}
      onClick={(event) => {
        event.preventDefault()
        onClick?.()
      }}
    >
      {children}
    </a>
  ),
}))

const PROJECTS = [
  { id: 'tools', name: 'tools', path: 'D:/Tools', runsCount: 0 },
  { id: 'game', name: 'game', path: 'D:/Game', runsCount: 0 },
]

function chat(source: string) {
  return renderPage(
    <SessionIdContext.Provider value="s1">
      <SessionCwdContext.Provider value={'D:\\Game\\worktree'}>
        <Markdown source={source} chat />
      </SessionCwdContext.Provider>
    </SessionIdContext.Provider>,
  )
}

afterEach(() => vi.unstubAllGlobals())

describe('Unity cards in a session chat', () => {
  it('folds the cited assets and asks nothing before « Afficher ici »', async () => {
    const calls = mockFetch({ 'GET /projects': { body: PROJECTS } })
    chat('J’ai corrigé `Assets/Prefabs/Hero.prefab` et le clip D:\\Game\\Assets\\Audio\\jump.wav.')
    expect(await screen.findByRole('region', { name: 'Unity Prefab Hero.prefab' })).toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'Unity Audio jump.wav' })).toBeInTheDocument()
    expect(screen.getAllByRole('link', { name: 'Unity ↗' })[0]).toHaveAttribute('href', '/unity?tab=prefabs&path=Assets%2FPrefabs%2FHero.prefab')
    expect(calls.filter((call) => call.path.startsWith('/unity'))).toEqual([])
  })

  it('opens the tool on the session project', async () => {
    const calls = mockFetch({ 'GET /projects': { body: PROJECTS }, 'GET /unity/audio': { body: [] } })
    chat('Le son Assets/Audio/jump.wav')
    const card = await screen.findByRole('region', { name: 'Unity Audio jump.wav' })
    fireEvent.click(screen.getByRole('button', { name: 'Afficher ici' }))
    expect(await screen.findByText(/Clip introuvable/)).toBeInTheDocument()
    expect(card).toHaveTextContent('Assets/Audio/jump.wav')
    await waitFor(() => expect(calls.some((call) => call.path === '/unity/audio?project=game')).toBe(true))
    fireEvent.click(screen.getByRole('button', { name: 'Replier' }))
    expect(screen.queryByText(/Clip introuvable/)).toBeNull()
    // The tool's chunk is loaded: opening again shows it at once, with no loading line in between.
    fireEvent.click(screen.getByRole('button', { name: 'Afficher ici' }))
    expect(screen.getByText(/Clip introuvable/)).toBeInTheDocument()
  })

  it('shows a ::unity line open, once, without a duplicate card', async () => {
    const calls = mockFetch({ 'GET /projects': { body: PROJECTS }, 'GET /unity/prefab': { status: 404, body: { error: 'not found' } } })
    chat('Voici le prefab :\n\n::unity{tool="prefab" path="Assets/Prefabs/Hero.prefab"}\n\nCf. Assets/Prefabs/Hero.prefab')
    expect(await screen.findByRole('button', { name: 'Replier' })).toBeInTheDocument()
    expect(screen.getAllByRole('region', { name: /^Unity / })).toHaveLength(1)
    await waitFor(() => expect(calls.some((call) => call.path === '/unity/prefab?project=game&path=Assets%2FPrefabs%2FHero.prefab')).toBe(true))
  })

  it('selects the session project before going to the Unity page', async () => {
    mockFetch({ 'GET /projects': { body: PROJECTS } })
    localStorage.setItem('aidp-studio.project', 'tools')
    chat('Le son Assets/Audio/jump.wav')
    await screen.findByRole('region', { name: 'Unity Audio jump.wav' })
    await waitFor(() => expect(screen.getByRole('link', { name: 'Unity ↗' })).toBeInTheDocument())
    fireEvent.click(screen.getByRole('link', { name: 'Unity ↗' }))
    await waitFor(() => expect(localStorage.getItem('aidp-studio.project')).toBe('game'))
  })

  it('shows six ::unity cards at most and says how many are left', async () => {
    mockFetch({ 'GET /projects': { body: PROJECTS } })
    const lines = Array.from({ length: 8 }, (_, index) => `::unity{tool="prefab" path="Assets/P${index}.prefab"}`)
    chat(lines.join('\n\n'))
    expect(await screen.findAllByRole('region', { name: /^Unity / })).toHaveLength(6)
    expect(screen.getByText('2 autres cartes Unity non affichées')).toBeInTheDocument()
  })

  it('adds nothing outside a session', () => {
    mockFetch({ 'GET /projects': { body: PROJECTS } })
    renderPage(<Markdown source="Assets/Prefabs/Hero.prefab" chat />)
    expect(screen.queryByRole('region', { name: /^Unity / })).toBeNull()
  })
})
