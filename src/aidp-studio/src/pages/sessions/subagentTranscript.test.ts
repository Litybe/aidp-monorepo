import { describe, expect, it } from 'vitest'
import type { SubagentUsage } from '../../api/generated/SubagentUsage'
import { matchSubagentUsage, parseHeaderStartedMs, parseSubagentTranscript } from './subagentTranscript'

const SAMPLE = [
  '=== Hermes subagent live transcript ===',
  'delegation: deleg_dcf57f71   task: 0',
  'goal: Cartographier le daemon Rust',
  'started: 2026-12-30 12:25:00',
  '========================================',
  '12:25:00 start    | Cartographier le daemon Rust',
  '12:25:04 tool     | -> terminal(rg -n "tag_active_subagents" src/aidp)',
  '12:25:05 result   | terminal ok 1.1s: {"output": "ok"}',
  '12:25:08 tool     | -> read_file(src/aidp/session_activity.rs)',
  '12:25:09 result   | read_file err 0.3s: missing',
  '12:25:20 final    | status=completed duration=19.47s summary: Cartographie faite.',
  '12:25:20 final    | end status=completed exit_reason=completed',
].join('\n')

describe('parseSubagentTranscript', () => {
  it('extracts metadata and pairs tool calls with their result status and duration', () => {
    const parsed = parseSubagentTranscript(SAMPLE)
    expect(parsed.meta).toMatchObject({
      delegation: 'deleg_dcf57f71',
      task: '0',
      goal: 'Cartographier le daemon Rust',
      started: '2026-12-30 12:25:00',
    })
    expect(parsed.entries.map((e) => [e.ts, e.kind, e.tool, e.status, e.duration])).toEqual([
      ['12:25:00', 'start', undefined, undefined, undefined],
      ['12:25:04', 'tool', 'terminal', 'ok', '1.1s'],
      ['12:25:08', 'tool', 'read_file', 'err', '0.3s'],
      ['12:25:20', 'final', 'completed', 'ok', '19.47s'],
    ])
    expect(parsed.entries[1]?.target).toBe('rg -n "tag_active_subagents" src/aidp')
  })

  it('returns no entries for unstructured text', () => {
    expect(parseSubagentTranscript('plain output').entries).toEqual([])
  })
})

describe('matchSubagentUsage', () => {
  const base = parseHeaderStartedMs('2026-12-30 12:25:00')!
  const row = (id: string, model: string, deltaMs: number, costUsd: number): SubagentUsage => ({
    id,
    model,
    startedAt: base + deltaMs,
    inputTokens: 100,
    outputTokens: 50,
    cacheReadTokens: 1000,
    cacheWriteTokens: 200,
    costUsd,
  })

  it('matches a single child or narrows a batch by raw model, else sums the batch', () => {
    expect(matchSubagentUsage([row('a', 'claude-haiku-5-5', 0, 0.01)], base, null)).toMatchObject({
      isBatch: false,
      costUsd: 0.01,
    })
    expect(
      matchSubagentUsage(
        [row('a', 'claude-haiku-5-5', 0, 0.01), row('b', 'claude-sonnet-5-6', 0, 0.2)],
        base,
        'claude-sonnet-5-6 · low',
      ),
    ).toMatchObject({ isBatch: false, costUsd: 0.2 })
    expect(
      matchSubagentUsage([row('a', 'claude-haiku-5-5', 0, 0.01), row('b', 'claude-haiku-5-5', 0, 0.02)], base, 'claude-haiku-5-5'),
    ).toMatchObject({ isBatch: true, batchCount: 2, costUsd: 0.03 })
  })
})
