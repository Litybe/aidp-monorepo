import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { DictationButton } from './DictationButton'

class FakeSocket {
  static last: FakeSocket
  binaryType = ''
  sent: Record<string, Record<string, unknown>>[] = []
  onopen?: () => void
  onmessage?: (event: { data: string }) => void
  onclose?: (event: { reason: string }) => void
  close = vi.fn()
  constructor(public url: string) {
    FakeSocket.last = this
  }
  send(message: string) {
    this.sent.push(JSON.parse(message) as Record<string, Record<string, unknown>>)
  }
  receive(message: object) {
    act(() => this.onmessage?.({ data: JSON.stringify(message) }))
  }
}

const stopTrack = vi.fn()
let port: { onmessage?: (event: { data: ArrayBuffer }) => void }
const browserStart = vi.fn()

function answer(status: number, body: object) {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } }))))
}

async function record(onAppend: (text: string) => void) {
  render(<DictationButton onAppend={onAppend} />)
  fireEvent.click(screen.getByLabelText('Dicter'))
  await waitFor(() => expect(screen.getByLabelText('Dicter').getAttribute('aria-pressed')).toBe('true'))
  return FakeSocket.last
}

describe('Gemini dictation', () => {
  beforeEach(() => {
    Object.defineProperty(window, 'isSecureContext', { value: true, configurable: true })
    port = {}
    vi.stubGlobal('webkitSpeechRecognition', class {
      start = browserStart
      abort() {}
    })
    vi.stubGlobal('WebSocket', FakeSocket)
    vi.stubGlobal('AudioContext', class {
      state = 'running'
      audioWorklet = { addModule: () => Promise.resolve() }
      createMediaStreamSource = () => ({ connect: () => {} })
      close = () => Promise.resolve()
    })
    vi.stubGlobal('AudioWorkletNode', class {
      port = port
    })
    URL.createObjectURL = () => 'blob:pcm'
    URL.revokeObjectURL = () => {}
    Object.defineProperty(navigator, 'mediaDevices', {
      value: { getUserMedia: () => Promise.resolve({ getTracks: () => [{ stop: stopTrack }] }) },
      configurable: true,
    })
    answer(200, { token: 'auth_tokens/one', vocabulary: ['worktree'] })
  })
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.clearAllMocks()
    delete (navigator as unknown as Record<string, unknown>)['mediaDevices']
  })

  it('keeps the first words, never ends on a pause and appends the final text after stop', async () => {
    const onAppend = vi.fn()
    const socket = await record(onAppend)
    expect(socket.url).toContain('access_token=auth_tokens%2Fone')
    port.onmessage?.({ data: new Int16Array([1, 2]).buffer })
    expect(socket.sent).toEqual([])
    act(() => socket.onopen?.())
    expect(socket.sent[0]?.['setup']).toMatchObject({
      realtimeInputConfig: { automaticActivityDetection: { disabled: true } },
      inputAudioTranscription: { customVocabulary: ['worktree'] },
    })
    socket.receive({ setupComplete: {} })
    expect(socket.sent.slice(1).map((message) => Object.keys(message['realtimeInput'] ?? {})[0])).toEqual(['activityStart', 'audio'])

    socket.receive({ serverContent: { interimInputTranscription: { text: 'ouvre le' } } })
    expect(screen.getByRole('status').textContent).toBe('ouvre le')
    expect(onAppend).not.toHaveBeenCalled()

    fireEvent.click(screen.getByLabelText('Dicter'))
    expect(stopTrack).toHaveBeenCalled()
    expect(socket.sent.at(-1)).toEqual({ realtimeInput: { activityEnd: {} } })
    socket.receive({ serverContent: { inputTranscription: { text: ' Ouvre le worktree. ' }, generationComplete: true } })
    expect(onAppend.mock.calls).toEqual([['Ouvre le worktree.']])
    expect(screen.getByLabelText('Dicter').getAttribute('aria-pressed')).toBe('false')
  })

  it('keeps the previewed text when the connection drops', async () => {
    const onAppend = vi.fn()
    const socket = await record(onAppend)
    socket.receive({ serverContent: { interimInputTranscription: { text: 'texte dicté' } } })
    act(() => socket.onclose?.({ reason: '' }))
    expect(onAppend.mock.calls).toEqual([['texte dicté']])
    expect(screen.getByRole('status').textContent).toContain('connexion à Gemini perdue')
    expect(stopTrack).toHaveBeenCalled()
  })

  it('goes before the phone recognizer, which takes over without a key', async () => {
    const bridge = { start: vi.fn(), stop: vi.fn() }
    vi.stubGlobal('AidpSpeech', bridge)
    await record(() => {})
    expect(bridge.start).not.toHaveBeenCalled()
    cleanup()

    answer(404, { error: 'no key', code: 'not_found' })
    await record(() => {})
    expect(bridge.start).toHaveBeenCalledWith('fr-FR')
    fireEvent.click(screen.getByLabelText('Dicter'))
    expect(bridge.stop).toHaveBeenCalledTimes(1)
  })

  it('falls back to the browser recognizer, silently without a key and with a reason otherwise', async () => {
    answer(404, { error: 'no key', code: 'not_found' })
    const { unmount } = render(<DictationButton onAppend={() => {}} />)
    fireEvent.click(screen.getByLabelText('Dicter'))
    await waitFor(() => expect(browserStart).toHaveBeenCalledTimes(1))
    expect(screen.queryByRole('status')).toBeNull()
    unmount()

    answer(502, { error: 'refused', code: 'upstream' })
    render(<DictationButton onAppend={() => {}} />)
    fireEvent.click(screen.getByLabelText('Dicter'))
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('Gemini indisponible (refused)'))
    expect(browserStart).toHaveBeenCalledTimes(2)
  })
})
