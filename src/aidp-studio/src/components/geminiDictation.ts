import { apiPost, isMissing } from '../api/http'
import type { DictationSession } from '../api/generated/DictationSession'

const LIVE_URL =
  'wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContentConstrained'
const MODEL = 'models/gemini-transcribe-live-1'
const SAMPLE_RATE = 16_000
/** Google closes a live session at 10 minutes: stop just before, so the end of the text is not lost. */
const MAX_DURATION_MS = 9.5 * 60_000
/** Longest wait for the final text after stop; the preview is kept when it does not come. */
const FINAL_TIMEOUT_MS = 8000
/** The final text may come in several messages: end once none came for this long. */
const FINAL_QUIET_MS = 1200

/** Groups the microphone into 100 ms chunks. */
const WORKLET = `registerProcessor('pcm', class extends AudioWorkletProcessor {
  constructor() { super(); this.chunk = new Int16Array(${SAMPLE_RATE / 10}); this.size = 0 }
  process([input]) {
    for (const sample of input[0] ?? []) {
      this.chunk[this.size++] = Math.max(-1, Math.min(1, sample)) * 32767
      if (this.size === this.chunk.length) { this.port.postMessage(this.chunk.slice().buffer); this.size = 0 }
    }
    return true
  }
})`

interface ServerMessage {
  setupComplete?: unknown
  serverContent?: { interimInputTranscription?: { text?: string }; inputTranscription?: { text?: string }; generationComplete?: boolean }
}

export interface DictationHandlers {
  /** The microphone is open: the user can talk. */
  onListening(): void
  onInterim(text: string): void
  onFinal(text: string): void
  onError(message: string): void
  /** Gemini cannot be used and nothing was recorded; `reason` is null when no key is configured. */
  onUnavailable(reason: string | null): void
  onEnd(): void
}

export interface LiveDictation {
  /** Closes the microphone, then delivers the final text. */
  stop(): void
  /** Drops everything, without any further callback. */
  cancel(): void
}

function base64(buffer: ArrayBuffer): string {
  return btoa(String.fromCharCode(...new Uint8Array(buffer)))
}

/** Streams the microphone to Gemini until `stop()`: a pause never ends the dictation. */
export function startGeminiDictation(on: DictationHandlers): LiveDictation {
  let phase: 'starting' | 'recording' | 'stopping' | 'ended' = 'starting'
  let ready = false
  let interim = ''
  let socket: WebSocket | undefined
  let stream: MediaStream | undefined
  let audio: AudioContext | undefined
  let limit: ReturnType<typeof setTimeout> | undefined
  let ending: ReturnType<typeof setTimeout> | undefined
  const waiting: string[] = []
  const over = () => phase === 'ended'

  const closeMicrophone = () => {
    clearTimeout(limit)
    stream?.getTracks().forEach((track) => track.stop())
    if (audio && audio.state !== 'closed') void audio.close()
  }
  const release = () => {
    phase = 'ended'
    clearTimeout(ending)
    closeMicrophone()
    socket?.close()
  }
  const finish = () => {
    if (over()) return
    release()
    if (interim.trim()) on.onFinal(interim.trim())
    on.onEnd()
  }
  const sendInput = (realtimeInput: object) => {
    const message = JSON.stringify({ realtimeInput })
    if (ready) socket?.send(message)
    else waiting.push(message)
  }
  const stop = () => {
    if (phase === 'starting') return finish()
    if (phase !== 'recording') return
    phase = 'stopping'
    closeMicrophone()
    sendInput({ activityEnd: {} })
    ending = setTimeout(finish, FINAL_TIMEOUT_MS)
  }
  const receive = (message: ServerMessage) => {
    if (message.setupComplete) {
      ready = true
      waiting.splice(0).forEach((queued) => socket?.send(queued))
    }
    const content = message.serverContent
    if (content?.interimInputTranscription?.text) {
      interim = content.interimInputTranscription.text
      on.onInterim(interim)
    }
    if (content?.inputTranscription?.text) {
      interim = ''
      on.onInterim('')
      on.onFinal(content.inputTranscription.text.trim())
      if (phase === 'stopping') {
        clearTimeout(ending)
        ending = setTimeout(finish, FINAL_QUIET_MS)
      }
    }
    if (content?.generationComplete && phase === 'stopping') finish()
  }
  const connect = ({ token, vocabulary }: DictationSession) => {
    socket = new WebSocket(`${LIVE_URL}?access_token=${encodeURIComponent(token)}`)
    socket.binaryType = 'arraybuffer'
    socket.onopen = () =>
      socket?.send(
        JSON.stringify({
          setup: {
            model: MODEL,
            generationConfig: { responseModalities: ['TEXT'] },
            realtimeInputConfig: { automaticActivityDetection: { disabled: true } },
            inputAudioTranscription: { languageCodes: ['fr-FR', 'en-US'], customVocabulary: vocabulary },
          },
        }),
      )
    socket.onmessage = ({ data }: MessageEvent<string | ArrayBuffer>) => {
      if (!over()) receive(JSON.parse(typeof data === 'string' ? data : new TextDecoder().decode(data)) as ServerMessage)
    }
    socket.onclose = ({ reason }) => {
      if (over()) return
      on.onError(`Dictée : connexion à Gemini perdue${reason ? ` (${reason})` : ''}.`)
      finish()
    }
  }
  const record = async () => {
    stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true } })
    if (over()) return closeMicrophone()
    audio = new AudioContext({ sampleRate: SAMPLE_RATE })
    const module = URL.createObjectURL(new Blob([WORKLET], { type: 'text/javascript' }))
    try {
      await audio.audioWorklet.addModule(module)
    } finally {
      URL.revokeObjectURL(module)
    }
    if (over()) return
    const node = new AudioWorkletNode(audio, 'pcm')
    sendInput({ activityStart: {} })
    node.port.onmessage = ({ data }: MessageEvent<ArrayBuffer>) => {
      if (phase === 'recording') sendInput({ audio: { data: base64(data), mimeType: `audio/pcm;rate=${SAMPLE_RATE}` } })
    }
    audio.createMediaStreamSource(stream).connect(node)
    phase = 'recording'
    limit = setTimeout(() => {
      on.onError('Dictée arrêtée : limite de 10 minutes.')
      stop()
    }, MAX_DURATION_MS)
    on.onListening()
  }
  const start = async () => {
    let session: DictationSession
    try {
      session = await apiPost<DictationSession>('/dictation/session')
    } catch (error) {
      if (over()) return
      release()
      return on.onUnavailable(isMissing(error) ? null : error instanceof Error ? error.message : String(error))
    }
    if (over()) return
    connect(session)
    try {
      await record()
    } catch (error) {
      if (over()) return
      const denied = error instanceof DOMException && error.name === 'NotAllowedError'
      on.onError(denied ? 'Micro refusé.' : `Dictée : ${error instanceof Error ? error.message : String(error)}`)
      finish()
    }
  }
  void start()
  return { stop, cancel: release }
}
