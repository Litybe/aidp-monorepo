import { renderHook, act } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { StreamLine } from '../../api/types'
import { effortOfEvent, groupByParent, groupByProvider, imagesByTool, linesOfEvent, liveTranscriptsOf, modelOfEvent, reviewDetail, shortModelLabel, StreamBuffer, useSessionStream } from './stream'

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

describe('an image cited in a text still being written', () => {
  const feed = (...events: [string, string][]) => {
    const buffer = new StreamBuffer()
    for (const [kind, value] of events) buffer.push(linesOfEvent({ type: 'event', event: kind === 'image' ? { kind, path: value } : { kind, text: value } }))
    return buffer.snapshot().map((line) => [line.kind, line.text])
  }
  it('never cuts the line that follows it', () => {
    expect(feed(['text', 'Un\nMEDIA:W:/a.png\n\n**M'], ['image', 'W:/a.png'], ['text', '2.** Deux'], ['text', ' fin'])).toEqual([
      ['text', 'Un\nMEDIA:W:/a.png\n\n'],
      ['image', 'W:/a.png'],
      ['text', '**M2.** Deux fin'],
    ])
  })
  it('stays under the sentence that cites it when the message starts there', () => {
    expect(feed(['text', '\n\nVoir W:/a.png, W:/b.png'], ['image', 'W:/a.png'], ['image', 'W:/b.png'], ['text', ' et la'], ['text', ' suite'])).toEqual([
      ['text', '\n\nVoir W:/a.png, W:/b.png et la suite'],
      ['image', 'W:/a.png'],
      ['image', 'W:/b.png'],
    ])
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

const sseResponse = (chunks: string[]) => {
  const encoder = new TextEncoder()
  let index = 0
  return new Response(
    new ReadableStream<Uint8Array>({
      pull(controller) {
        const chunk = chunks[index++]
        if (chunk === undefined) controller.close()
        else controller.enqueue(encoder.encode(chunk))
      },
    }),
    { status: 200, headers: { 'Content-Type': 'text/event-stream' } },
  )
}

describe('useSessionStream reconnect', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('reconnects after a drop without clearing or duplicating lines', async () => {
    const line1 = 'data: ' + JSON.stringify({ type: 'event', event: { kind: 'text', text: 'hello' } }) + '\n\n'
    const line2 = 'data: ' + JSON.stringify({ type: 'event', event: { kind: 'text', text: 'world' } }) + '\n\n'
    const done = 'data: ' + JSON.stringify({ type: 'done' }) + '\n\n'
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(sseResponse([line1]))
      .mockResolvedValueOnce(sseResponse([line1, line2, done]))
    vi.stubGlobal('fetch', fetchMock)

    const { result } = renderHook(() => useSessionStream('s-reconnect', true))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(350)
    })
    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(result.current.lines.map((line) => line.text)).toEqual(['hello'])
    expect(result.current.status).toBe('open')

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000)
    })
    expect(fetchMock).toHaveBeenCalledTimes(2)
    await act(async () => {
      await vi.advanceTimersByTimeAsync(350)
    })
    expect(result.current.lines.map((line) => line.text)).toEqual(['helloworld', 'session terminée (?)'])
    expect(result.current.status).toBe('ended')
  })

  it('reopens an ended stream when the session is relaunched under its id', async () => {
    const line1 = 'data: ' + JSON.stringify({ type: 'event', event: { kind: 'text', text: 'hello' } }) + '\n\n'
    const line2 = 'data: ' + JSON.stringify({ type: 'event', event: { kind: 'user_message', text: 'go on' } }) + '\n\n'
    const done = 'data: ' + JSON.stringify({ type: 'done' }) + '\n\n'
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(sseResponse([line1, done]))
      .mockResolvedValueOnce(sseResponse([line1, line2]))
    vi.stubGlobal('fetch', fetchMock)

    const { result, rerender } = renderHook(({ live }) => useSessionStream('s-relaunch', true, live), { initialProps: { live: false } })
    await act(async () => {
      await vi.advanceTimersByTimeAsync(350)
    })
    expect(result.current.status).toBe('ended')
    rerender({ live: true })
    await act(async () => {
      await vi.advanceTimersByTimeAsync(350)
    })
    expect(fetchMock).toHaveBeenCalledTimes(2)
    expect(result.current.lines.map((line) => line.text)).toEqual(['hello', 'go on'])
    expect(result.current.status).toBe('open')
  })

  it('marks stream unavailable on 404 without retrying', async () => {
    const fetchMock = vi.fn().mockResolvedValue(new Response('', { status: 404 }))
    vi.stubGlobal('fetch', fetchMock)

    const { result } = renderHook(() => useSessionStream('s-404', true))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500)
    })
    expect(result.current.status).toBe('unavailable')
    expect(fetchMock).toHaveBeenCalledTimes(1)
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10_000)
    })
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it('increases reconnect delay on repeated immediate closes', async () => {
    const fetchMock = vi.fn().mockImplementation(() => Promise.resolve(sseResponse([])))
    vi.stubGlobal('fetch', fetchMock)

    renderHook(() => useSessionStream('s-flapping', true))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0)
    })
    expect(fetchMock).toHaveBeenCalledTimes(1)

    await act(async () => {
      await vi.advanceTimersByTimeAsync(999)
    })
    expect(fetchMock).toHaveBeenCalledTimes(1)
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1)
    })
    expect(fetchMock).toHaveBeenCalledTimes(2)

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1999)
    })
    expect(fetchMock).toHaveBeenCalledTimes(2)
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1)
    })
    expect(fetchMock).toHaveBeenCalledTimes(3)

    await act(async () => {
      await vi.advanceTimersByTimeAsync(3999)
    })
    expect(fetchMock).toHaveBeenCalledTimes(3)
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1)
    })
    expect(fetchMock).toHaveBeenCalledTimes(4)
  })
})
