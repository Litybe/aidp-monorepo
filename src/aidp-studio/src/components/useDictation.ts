import { useCallback, useEffect, useRef, useState } from 'react'
import { startGeminiDictation, type LiveDictation } from './geminiDictation'

/** The few Web Speech members used; not in the TS DOM lib. */
interface Recognition {
  lang: string
  continuous: boolean
  interimResults: boolean
  onresult: ((event: { resultIndex: number; results: ArrayLike<{ isFinal: boolean; 0: { transcript: string } }> }) => void) | null
  onerror: ((event: { error: string }) => void) | null
  onend: (() => void) | null
  start(): void
  stop(): void
  abort(): void
}
type RecognitionCtor = new () => Recognition

function ctor(): RecognitionCtor | null {
  if (typeof window === 'undefined' || !window.isSecureContext) return null
  const w = window as unknown as { SpeechRecognition?: RecognitionCtor; webkitSpeechRecognition?: RecognitionCtor }
  return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null
}

/** Android shell bridge (MainActivity.kt): native recognizer, events pushed to `window.__aidpSpeech`. */
interface NativeSpeech {
  start(lang: string): void
  stop(): void
}
type NativeEvent = { type: 'partial' | 'final'; text: string } | { type: 'error'; code: string | number; message: string } | { type: 'end' }
type SpeechWindow = { AidpSpeech?: NativeSpeech; __aidpSpeech?: ((event: NativeEvent) => void) | undefined }

function native(): NativeSpeech | null {
  return typeof window === 'undefined' ? null : ((window as unknown as SpeechWindow).AidpSpeech ?? null)
}

const ERRORS: Record<string, string> = {
  'not-allowed': 'Micro refusé.',
  'service-not-allowed': 'Micro refusé.',
  'no-speech': 'Aucune voix détectée.',
}

/** Dictation through Gemini when the daemon holds a key, else through the phone's or the browser's recognizer (fr-FR). Final text goes to `onFinal`, never sent. `supported` is false without the API or a secure context. */
export function useDictation(onFinal: (text: string) => void) {
  const supported = native() !== null || ctor() !== null
  const [recording, setRecording] = useState(false)
  const [interim, setInterim] = useState('')
  const [error, setError] = useState<string | null>(null)
  const recognition = useRef<Recognition | null>(null)
  const callback = useRef(onFinal)
  useEffect(() => {
    callback.current = onFinal
  })
  const nativeOn = useRef(false)
  const live = useRef<LiveDictation | null>(null)
  useEffect(
    () => () => {
      live.current?.cancel()
      live.current = null
      if (nativeOn.current) {
        delete (window as unknown as SpeechWindow).__aidpSpeech
        nativeOn.current = false
        native()?.stop()
      }
      const r = recognition.current
      if (!r) return
      r.onresult = null
      r.onend = null
      r.onerror = null
      r.abort()
      recognition.current = null
    },
    [],
  )
  const startBrowser = useCallback(() => {
    const Ctor = ctor()
    if (!Ctor) return
    const next = new Ctor()
    next.lang = 'fr-FR'
    next.continuous = true
    next.interimResults = true
    next.onresult = (event) => {
      let partial = ''
      for (let i = event.resultIndex; i < event.results.length; i++) {
        const result = event.results[i]
        if (!result) continue
        if (result.isFinal) callback.current(result[0].transcript.trim())
        else partial += result[0].transcript
      }
      setInterim(partial)
    }
    next.onerror = (event) => setError(ERRORS[event.error] ?? `Dictée : ${event.error}`)
    next.onend = () => {
      recognition.current = null
      setRecording(false)
      setInterim('')
    }
    setError(null)
    recognition.current = next
    try {
      next.start()
      setRecording(true)
    } catch (e) {
      recognition.current = null
      setRecording(false)
      setError(`Dictée : ${e instanceof Error ? e.message : String(e)}`)
    }
  }, [])
  const startNative = useCallback((bridge: NativeSpeech) => {
    const w = window as unknown as SpeechWindow
    w.__aidpSpeech = (event) => {
      if (event.type === 'partial') setInterim(event.text)
      else if (event.type === 'final') {
        const text = event.text.trim()
        if (text) callback.current(text)
        setInterim('')
      } else if (event.type === 'error') setError(ERRORS[String(event.code)] ?? `Dictée : ${event.message}`)
      else {
        delete w.__aidpSpeech
        nativeOn.current = false
        setRecording(false)
        setInterim('')
      }
    }
    nativeOn.current = true
    setError(null)
    setRecording(true)
    bridge.start('fr-FR')
  }, [])
  const startFallback = useCallback(() => {
    const bridge = native()
    if (bridge) startNative(bridge)
    else startBrowser()
  }, [startBrowser, startNative])
  const toggle = useCallback(() => {
    if (nativeOn.current) {
      native()?.stop()
      return
    }
    if (recognition.current) {
      recognition.current.stop()
      return
    }
    if (live.current) {
      live.current.stop()
      return
    }
    setError(null)
    if (!navigator.mediaDevices) {
      startFallback()
      return
    }
    setInterim('Connexion…')
    live.current = startGeminiDictation({
      onListening: () => {
        setRecording(true)
        setInterim('')
      },
      onInterim: setInterim,
      onFinal: (text) => callback.current(text),
      onError: setError,
      onUnavailable: (reason) => {
        live.current = null
        setInterim('')
        startFallback()
        if (reason) setError(`Gemini indisponible (${reason}) : dictée de secours.`)
      },
      onEnd: () => {
        live.current = null
        setRecording(false)
        setInterim('')
      },
    })
  }, [startFallback])
  return { supported, recording, interim, error, toggle }
}

/** Appends dictated text to a field value, space separated. */
export function appendText(current: string, added: string): string {
  return added === '' ? current : current === '' || /\s$/.test(current) ? current + added : `${current} ${added}`
}
