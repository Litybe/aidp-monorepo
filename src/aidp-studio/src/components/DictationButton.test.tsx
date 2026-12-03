import { act, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { DictationButton } from './DictationButton'
import { appendText } from './useDictation'

describe('DictationButton', () => {
  afterEach(() => {
    delete (window as unknown as Record<string, unknown>)['webkitSpeechRecognition']
  })
  it('is hidden without the Speech API', () => {
    render(<DictationButton onAppend={() => {}} />)
    expect(screen.queryByLabelText('Dicter')).toBeNull()
  })
  it('shows with the API in a secure context', () => {
    Object.defineProperty(window, 'isSecureContext', { value: true, configurable: true })
    ;(window as unknown as Record<string, unknown>)['webkitSpeechRecognition'] = class {}
    render(<DictationButton onAppend={() => {}} />)
    expect(screen.getByLabelText('Dicter')).toBeTruthy()
  })
  it('appends with a space', () => {
    expect(appendText('a', 'b')).toBe('a b')
    expect(appendText('', 'b')).toBe('b')
  })
  it('appends every final result of one event', () => {
    Object.defineProperty(window, 'isSecureContext', { value: true, configurable: true })
    let rec: { onresult: (e: unknown) => void } | undefined
    ;(window as unknown as Record<string, unknown>)['webkitSpeechRecognition'] = class {
      constructor() {
        rec = this as never
      }
      start() {}
      stop() {}
      abort() {}
    }
    const onAppend = vi.fn()
    render(<DictationButton onAppend={onAppend} />)
    fireEvent.click(screen.getByLabelText('Dicter'))
    act(() => {
      rec?.onresult({ resultIndex: 0, results: [{ isFinal: true, 0: { transcript: ' a ' } }, { isFinal: true, 0: { transcript: 'b' } }] })
    })
    expect(onAppend.mock.calls).toEqual([['a'], ['b']])
  })

  describe('native bridge', () => {
    afterEach(() => {
      const w = window as unknown as Record<string, unknown>
      delete w['AidpSpeech']
      delete w['__aidpSpeech']
    })
    it('shows without secure context, final -> onAppend, error shown', () => {
      Object.defineProperty(window, 'isSecureContext', { value: false, configurable: true })
      const bridge = { start: vi.fn(), stop: vi.fn() }
      ;(window as unknown as Record<string, unknown>)['AidpSpeech'] = bridge
      const onAppend = vi.fn()
      render(<DictationButton onAppend={onAppend} />)
      fireEvent.click(screen.getByLabelText('Dicter'))
      expect(bridge.start).toHaveBeenCalledWith('fr-FR')
      const emit = (e: unknown) => act(() => (window as unknown as { __aidpSpeech: (e: unknown) => void }).__aidpSpeech(e))
      emit({ type: 'final', text: ' bonjour ' })
      expect(onAppend).toHaveBeenCalledWith('bonjour')
      emit({ type: 'error', code: 'not-allowed', message: 'permission' })
      expect(screen.getByRole('status').textContent).toBe('Micro refusé.')
      emit({ type: 'end' })
      expect((window as unknown as Record<string, unknown>)['__aidpSpeech']).toBeUndefined()
    })
  })
})
