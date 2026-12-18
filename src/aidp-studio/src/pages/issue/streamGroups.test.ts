import { describe, expect, it } from 'vitest'
import type { StreamLine } from '../../api/types'
import { effortOfEvent, groupByParent, groupByProvider, imagesByTool, linesOfEvent, liveTranscriptsOf, modelOfEvent, reviewDetail, shortModelLabel, StreamBuffer } from './stream'

const agentLine = (id: number, toolId: string): StreamLine => ({ id, kind: 'tool', text: 'Task', tool: { id: toolId, name: 'Task', role: 'agent', label: '', inputText: '' } })

describe('groupByParent', () => {
  it('moves child lines under their agent line by tool id', () => {
    const lines: StreamLine[] = [agentLine(0, 'a'), { id: 1, kind: 'text', text: 'hi', parent: 'a' }, { id: 2, kind: 'text', text: 'main' }, { id: 3, kind: 'text', text: 'orphan', parent: 'zzz' }]
    const { roots, children } = groupByParent(lines)
    expect(roots.map((line) => line.id)).toEqual([0, 2, 3])
    expect(children.get('a')?.map((line) => line.id)).toEqual([1])
  })

  it('tags nested recorded events with their parent and keeps nested text apart', () => {
    const nested = (text: string, parent?: string) => ({ type: 'event', event: { kind: 'text', text, ...(parent ? { parentToolUseId: parent } : {}) } })
    const buffer = new StreamBuffer()
    buffer.push(linesOfEvent(nested('a', 'p')))
    buffer.push(linesOfEvent(nested('b')))
    expect(buffer.snapshot().map((line) => line.parent)).toEqual(['p', undefined])
  })
})

describe('liveTranscriptsOf', () => {
  it('reads the Hermes live_transcripts list', () => {
    expect(liveTranscriptsOf(JSON.stringify({ live_transcripts: ['/a/task-0.log', '/a/task-1.log'], subagent_ids: ['x'] }))).toEqual(['/a/task-0.log', '/a/task-1.log'])
  })
  it('is empty for plain text or other JSON', () => {
    expect(liveTranscriptsOf('done')).toEqual([])
    expect(liveTranscriptsOf('{"a":1}')).toEqual([])
  })
})

describe('self-improvement review', () => {
  it('turns the Hermes review tool call into a review line in French', () => {
    const [line] = linesOfEvent({ type: 'event', event: { kind: 'tool_use', name: 'self_improvement_review', toolUseId: 'review-1', input: { summary: "Skill 'git-rebase' patched · Memory updated" } } })
    expect(line).toMatchObject({ kind: 'review', text: 'Skill « git-rebase » modifié · Mémoire mise à jour' })
    expect(reviewDetail('User profile updated')).toBe('Profil utilisateur mis à jour')
  })
})

describe('shortModelLabel', () => {
  it('drops the repeated provider prefix', () => {
    expect(shortModelLabel('Antigravity Subscription DirectSDK · Gemini 3 Pro')).toBe('Gemini 3 Pro')
    expect(shortModelLabel('Opus')).toBe('Opus')
  })
})

describe('groupByProvider', () => {
  it('groups provider:model ids in order', () => {
    const groups = groupByProvider([{ id: 'openai:gpt' }, { id: 'anthropic:opus' }, { id: 'openai:o3' }])
    expect(groups?.map((group) => [group.provider, group.choices.length])).toEqual([['openai', 2], ['anthropic', 1]])
  })
  it('keeps the name of a custom provider in its group', () => {
    const groups = groupByProvider([{ id: 'custom:freellm:a' }, { id: 'custom:freellm:b' }, { id: 'custom:other:a' }, { id: 'nous:x:y' }])
    expect(groups?.map((group) => [group.provider, group.choices.length])).toEqual([['custom:freellm', 2], ['custom:other', 1], ['nous', 1]])
  })
  it('returns null when no id has a provider', () => {
    expect(groupByProvider([{ id: 'opus' }, { id: 'sonnet' }])).toBeNull()
  })
})

describe('modelOfEvent', () => {
  it('reads model from model and init events', () => {
    expect(modelOfEvent({ event: { kind: 'model', model: 'opus' } })).toBe('opus')
    expect(modelOfEvent({ event: { kind: 'system', subtype: 'init', model: 'sonnet' } })).toBe('sonnet')
    expect(modelOfEvent({ event: { kind: 'text', model: 'opus' } })).toBeNull()
  })
})

describe('effortOfEvent', () => {
  it('reads effort from model and init events', () => {
    expect(effortOfEvent({ event: { kind: 'model', effort: 'high' } })).toBe('high')
    expect(effortOfEvent({ event: { kind: 'system', subtype: 'init', effort: 'low' } })).toBe('low')
    expect(effortOfEvent({ event: { kind: 'text', effort: 'low' } })).toBeNull()
  })
})

describe('imagesByTool', () => {
  it('maps images to the tool calls present in the stream', () => {
    const lines: StreamLine[] = [
      { id: 1, kind: 'tool', text: 'Read', tool: { id: 't1', name: 'Read', role: 'tool', label: '', inputText: '' } },
      { id: 2, kind: 'image', text: 'a.png', toolUseId: 't1' },
      { id: 3, kind: 'image', text: 'b.png', toolUseId: 'gone' },
      { id: 4, kind: 'image', text: 'c.png' },
    ]
    expect([...imagesByTool(lines)]).toEqual([['t1', ['a.png']]])
  })
})
