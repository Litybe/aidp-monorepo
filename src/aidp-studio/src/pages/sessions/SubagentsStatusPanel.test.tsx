import { fireEvent, render, screen } from '@testing-library/react'
import type { StreamLine } from '../../api/types'
import { backgroundRows, BackgroundPanel, runningSubagentRows, subagentRows, SubagentsStatusPanel, subagentsSummary, type SubagentRow } from './SubagentsStatusPanel'

const agent = (id: string, label: string, result?: { text: string; isError: boolean }): StreamLine => ({
  id: Math.random(),
  kind: 'tool',
  text: label,
  tool: { id, name: 'Task', role: 'agent', label, inputText: '', result },
})

describe('SubagentsStatusPanel', () => {
  it('summarises running sub-agents and lists one row per sub-agent with its state', () => {
    const rows = subagentRows([agent('sa-0', 'LECTURE'), agent('sa-1', 'RECHERCHE'), agent('sa-2', 'REVUE', { text: 'ok', isError: false })], undefined)
    render(<SubagentsStatusPanel rows={rows} sessionId="s1" now={Date.now()} />)
    expect(screen.getByText('3 sous-agents')).toBeInTheDocument()
    expect(screen.queryByText('En cours')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: /3 sous-agents/ }))
    expect(screen.getAllByText('En cours')).toHaveLength(2)
    expect(screen.getByText('Terminé')).toBeInTheDocument()
  })

  it('shows the model of a running row (activity) and of a finished delegate (result route)', () => {
    const sa = { id: 'c', kind: 'delegate' as const, label: 'LECTURE', startedAt: null, parentId: null, model: 'solar-mini-4-5:free', effort: null, transcriptPath: null }
    const done = 'Delegation results: 2 tasks in 96.14s\n\n✅ Task 1: completed (claude-sonnet-5-5, role=code, 79.38s)\nrésumé\n❌ Task 2: failed (upstage/solar-mini-4-5:free, 95.82s)'
    const rows = subagentRows([agent('x', 'FINI', { text: done, isError: false })], { total: 1, background: [], subagents: [sa] })
    expect(rows.map((r) => r.model)).toEqual(['claude-sonnet-5-5, upstage/solar-mini-4-5:free', 'solar-mini-4-5:free'])
    render(<SubagentsStatusPanel rows={rows} sessionId="s1" now={Date.now()} />)
    fireEvent.click(screen.getByRole('button', { name: /2 sous-agents/ }))
    expect(screen.getByText('solar-mini-4-5:free')).toBeInTheDocument()
    expect(screen.getByText('claude-sonnet-5-5, upstage/solar-mini-4-5:free')).toBeInTheDocument()
  })

  it('reports finished and blocked tallies, and folds on header click', () => {
    const rows = subagentRows([agent('a', 'X', { text: 'ok', isError: false }), agent('b', 'Y', { text: 'task blocked by policy', isError: true })], undefined)
    expect(subagentsSummary(rows).text).toBe('2 sous-agents')
    expect(subagentsSummary(subagentRows([agent('a', 'X', { text: 'ok', isError: false })], undefined)).text).toBe('1 sous-agent')
    render(<SubagentsStatusPanel rows={rows} sessionId="s1" now={Date.now()} />)
    expect(screen.getByRole('button', { name: /2 sous-agents/ })).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByText('Bloqué')).not.toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /2 sous-agents/ }))
    expect(screen.getByText('Bloqué')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /2 sous-agents/ }))
    expect(screen.queryByText('Bloqué')).not.toBeInTheDocument()
  })

  it('opens the result of a row without transcript, and adds running sub-agents known only by the activity', () => {
    const rows = subagentRows([agent('b', 'Y', { text: 'résultat Y', isError: false })], { total: 1, background: [], subagents: [{ id: 'c', kind: 'task', label: 'Z', startedAt: null, parentId: null, model: null, effort: null, transcriptPath: null }] })
    expect(rows.map((row) => row.id)).toEqual(['b', 'c'])
    render(<SubagentsStatusPanel rows={rows} sessionId="s1" now={Date.now()} />)
    fireEvent.click(screen.getByRole('button', { name: /sous-agents/ }))
    fireEvent.click(screen.getByRole('button', { name: /^Y/ }))
    expect(screen.getByText('résultat Y')).toBeInTheDocument()
  })

  it('merges an activity sub-agent with a stream row of another id (same transcript or same running label)', () => {
    const sa = (id: string, label: string, transcriptPath: string | null) => ({ id, kind: 'task' as const, label, startedAt: 42, parentId: null, model: null, effort: null, transcriptPath })
    const byLabel = subagentRows([agent('call_1', 'LECTURE api')], { total: 1, background: [], subagents: [sa('sa-0-x', 'LECTURE', 'C:\\t\\a.jsonl')] })
    expect(byLabel).toHaveLength(1)
    expect(byLabel[0]).toMatchObject({ id: 'call_1', startedAt: 42, transcript: 'C:\\t\\a.jsonl' })
    const done = agent('call_2', 'AUTRE', { text: JSON.stringify({ live_transcripts: ['C:\\T\\b.jsonl'] }), isError: false })
    const byPath = subagentRows([done], { total: 2, background: [], subagents: [sa('sa-1-y', 'zzz', null), sa('sa-2-z', 'yyy', 'c:/t/b.jsonl/')] })
    expect(byPath.map((row) => row.id)).toEqual(['call_2', 'sa-1-y'])
  })

  it('lists background runs and running tools under a foldable header', () => {
    const tool: StreamLine = { id: 9, kind: 'tool', text: 'Bash · vite --port 4179', tool: { id: 't', name: 'Bash', role: 'tool', label: '', inputText: '' } }
    const rows = backgroundRows([tool, agent('x', 'A')], { total: 1, subagents: [], background: [{ runId: 'r', label: 'wf', status: 'running', progress: 'dev [build] en cours' }] })
    expect(rows.map((row) => row.label)).toEqual(['dev [build] en cours', 'Bash · vite --port 4179'])
    render(<BackgroundPanel rows={rows} />)
    expect(screen.queryByText('Bash · vite --port 4179')).not.toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /2 arrière-plan/ }))
    expect(screen.getByText('Bash · vite --port 4179')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /2 arrière-plan/ }))
    expect(screen.queryByText('Bash · vite --port 4179')).not.toBeInTheDocument()
  })
})

describe('runningSubagentRows', () => {
  it('keeps only the running sub-agents, so the tabs count and list them alone', () => {
    const rows = subagentRows([agent('a', 'EN COURS'), agent('b', 'FINI', { text: 'ok', isError: false }), agent('c', 'ECHEC', { text: 'task blocked by policy', isError: true })], undefined)
    const running = runningSubagentRows(rows)
    expect(running.map((row) => row.id)).toEqual(['a'])
    expect(subagentsSummary(running).text).toBe('1 sous-agent')
    expect(runningSubagentRows([])).toEqual([])
  })
})

describe('SubagentsStatusPanel now', () => {
  it('shows the running duration from the explicit `now`', () => {
    const rows: SubagentRow[] = [{ id: 'a', label: 'X', state: 'running', transcript: null, result: null, startedAt: 1000, activity: null, model: null }]
    render(<SubagentsStatusPanel rows={rows} sessionId="s1" now={66_000} />)
    fireEvent.click(screen.getByRole('button', { name: /sous-agent/i }))
    expect(screen.getByText(/1 : 05/)).toBeInTheDocument()
  })
})

describe('SubagentsStatusPanel Steer & Stop', () => {
  it('shows Steer and Stop on running rows only, and steers with the typed message', () => {
    const rows = subagentRows([agent('a', 'EN COURS'), agent('b', 'FINI', { text: 'ok', isError: false })], undefined)
    const onSteer = vi.fn()
    const onStop = vi.fn()
    render(<SubagentsStatusPanel rows={rows} sessionId="s1" now={Date.now()} onSteer={onSteer} onStop={onStop} />)
    fireEvent.click(screen.getByRole('button', { name: /sous-agents/ }))
    expect(screen.getAllByRole('button', { name: 'Steer' })).toHaveLength(1)
    expect(screen.getAllByRole('button', { name: 'Stop' })).toHaveLength(1)
    fireEvent.click(screen.getByRole('button', { name: 'Stop' }))
    expect(onStop).toHaveBeenCalledWith('a')
    fireEvent.click(screen.getByRole('button', { name: 'Steer' }))
    fireEvent.change(screen.getByPlaceholderText('Consigne…'), { target: { value: 'va vite' } })
    fireEvent.click(screen.getByRole('button', { name: 'Envoyer' }))
    expect(onSteer).toHaveBeenCalledWith('a', 'va vite')
  })

  it('shows no controls without handlers', () => {
    render(<SubagentsStatusPanel rows={subagentRows([agent('a', 'X')], undefined)} sessionId="s1" now={Date.now()} />)
    expect(screen.queryByRole('button', { name: 'Stop' })).toBeNull()
  })
})
