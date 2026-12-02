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
})
