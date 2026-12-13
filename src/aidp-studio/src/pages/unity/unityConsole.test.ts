import { describe, expect, it } from 'vitest'
import { consumeComposerDraft, formatConsoleErrorForAgent, queueComposerDraft } from './unityConsole'

describe('unityConsole', () => {
  it('formats error with file:line and stack trace', () => {
    const text = formatConsoleErrorForAgent({
      id: '1',
      level: 'error',
      message: 'NullReferenceException',
      stack: 'at Player.Update() in Assets/Player.cs:42',
      file: 'Assets/Player.cs',
      line: 42,
      source: 'editor_log',
    })
    expect(text).toContain('Erreur Unity (Assets/Player.cs:42)')
    expect(text).toContain('NullReferenceException')
    expect(text).toContain('at Player.Update()')
  })

  it('queues and consumes composer drafts in sessionStorage without auto-sending', () => {
    window.sessionStorage.clear()
    queueComposerDraft('s1', 'first')
    queueComposerDraft('s1', 'second')
    expect(consumeComposerDraft('s1')).toBe('first\n\nsecond')
    expect(consumeComposerDraft('s1')).toBeNull()
  })
})
