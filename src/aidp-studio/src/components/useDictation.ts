import { useCallback, useEffect, useRef, useState } from 'react'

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

const ERRORS: Record<string, string> = {
  'not-allowed': 'Micro refusé.',
  'service-not-allowed': 'Micro refusé.',
  'no-speech': 'Aucune voix détectée.',
}

/** fr-FR dictation: final text goes to `onFinal`, never sent. `supported` is false without the API or a secure context. */
export function useDictation(onFinal: (text: string) => void) {
  const supported = ctor() !== null
  const [recording, setRecording] = useState(false)
  const [interim, setInterim] = useState('')
  const [error, setError] = useState<string | null>(null)
  const recognition = useRef<Recognition | null>(null)
  const callback = useRef(onFinal)
  useEffect(() => {
    callback.current = onFinal
  })
  useEffect(
    () => () => {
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
  const toggle = useCallback(() => {
    if (recognition.current) {
      recognition.current.stop()
      return
    }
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
  return { supported, recording, interim, error, toggle }
}

/** Appends dictated text to a field value, space separated. */
export function appendText(current: string, added: string): string {
  return added === '' ? current : current === '' || /\s$/.test(current) ? current + added : `${current} ${added}`
}
