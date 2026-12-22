import { TextInput } from '../../components/ui/Fields'
import { Button } from '../../components/ui/Button'
import { useEffect, useMemo, useRef, useState } from 'react'
import { Async } from '../../components/Async'
import { useActiveProjectParam } from '../../components/ProjectSelector'
import { CARD, H2 } from '../../components/ui/classes'
import { AgentRefActions, depsCommand } from './AgentRefActions'
import type { AudioClip } from './inspectTypes'
import { fetchUnityFile, useUnityAudio } from './queries'
import { formatBytes } from '../../lib/format'

const LOAD_TYPES = ['DecompressOnLoad', 'CompressedInMemory', 'Streaming']
const PEAKS = 600

/** Max absolute amplitude per column of a decoded buffer. */
function peaksOf(buffer: AudioBuffer): number[] {
  const data = buffer.getChannelData(0)
  const step = Math.max(1, Math.floor(data.length / PEAKS))
  return Array.from({ length: PEAKS }, (_, column) => {
    let max = 0
    for (let i = column * step; i < Math.min(data.length, (column + 1) * step); i++) max = Math.max(max, Math.abs(data[i] ?? 0))
    return max
  })
}

function Player({ clip }: { clip: AudioClip }) {
  const { project } = useActiveProjectParam()
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const contextRef = useRef<AudioContext | null>(null)
  const sourceRef = useRef<AudioBufferSourceNode | null>(null)
  const [buffer, setBuffer] = useState<AudioBuffer | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [pitch, setPitch] = useState(0)
  const [loop, setLoop] = useState(false)
  const [playing, setPlaying] = useState(false)

  useEffect(() => {
    const controller = new AbortController()
    void (async () => {
      try {
        const bytes = await (await fetchUnityFile(project, clip.path, controller.signal)).arrayBuffer()
        contextRef.current ??= new AudioContext()
        const decoded = await contextRef.current.decodeAudioData(bytes)
        if (!controller.signal.aborted) setBuffer(decoded)
      } catch (failure) {
        if (!controller.signal.aborted) setError(failure instanceof Error ? failure.message : 'Décodage impossible')
      }
    })()
    return () => {
      controller.abort()
      sourceRef.current?.stop()
    }
  }, [project, clip.path])

  useEffect(() => () => void contextRef.current?.close(), [])

  useEffect(() => {
    const canvas = canvasRef.current
    const context = canvas?.getContext('2d')
    if (!canvas || !context || !buffer) return
    context.clearRect(0, 0, canvas.width, canvas.height)
    context.fillStyle = '#7aa2f7'
    const middle = canvas.height / 2
    peaksOf(buffer).forEach((peak, column) => {
      const half = Math.max(1, peak * middle)
      context.fillRect(column, middle - half, 1, half * 2)
    })
  }, [buffer])

  const stop = () => {
    sourceRef.current?.stop()
    sourceRef.current = null
    setPlaying(false)
  }
  const play = () => {
    const context = contextRef.current
    if (!context || !buffer) return
    stop()
    const source = context.createBufferSource()
    source.buffer = buffer
    source.loop = loop
    // Pitch randomizer: playback rate within +/- pitch %.
    source.playbackRate.value = 1 + ((Math.random() * 2 - 1) * pitch) / 100
    source.connect(context.destination)
    source.onended = () => {
      if (sourceRef.current === source) setPlaying(false)
    }
    void context.resume()
    source.start()
    sourceRef.current = source
    setPlaying(true)
  }
  const mono = clip.force_to_mono
  const detail = `loadType ${LOAD_TYPES[clip.load_type ?? -1] ?? '?'}, forceToMono ${mono ?? '?'}, ${formatBytes(clip.size_bytes)}${clip.warnings.length ? `; ${clip.warnings.join('; ')}` : ''}`

  return (
    <section className={`${CARD} flex flex-col gap-3`} aria-label="Lecteur audio">
      <h2 className={H2}>{clip.path}</h2>
      {error ? <p role="alert" className="text-err">{error}</p> : null}
      {!buffer && !error ? <p className="text-ink-muted">Chargement…</p> : null}
      <canvas ref={canvasRef} width={PEAKS} height={96} className="h-24 w-full rounded border border-line bg-raised" aria-label="Forme d'onde" />
      <div className="flex flex-wrap items-center gap-3 text-xs">
        <Button disabled={!buffer} onClick={playing ? stop : play}>
          {playing ? 'Stop' : 'Play'}
        </Button>
        <label className="flex items-center gap-2">
          Pitch ±{pitch}%
          <input type="range" min={0} max={50} step={1} value={pitch} onChange={(event) => setPitch(Number(event.target.value))} />
        </label>
        <label className="flex items-center gap-1">
          <input type="checkbox" checked={loop} onChange={(event) => setLoop(event.target.checked)} /> Loop
        </label>
      </div>
      <div className="flex flex-wrap gap-2 text-[11px]">
        <span className={clip.load_type === 0 && clip.size_bytes > 2 * 1024 * 1024 ? 'text-accent' : 'text-ink-muted'}>LoadType: {LOAD_TYPES[clip.load_type ?? -1] ?? '?'}</span>
        <span className={mono === false && clip.size_bytes < 300 * 1024 ? 'text-accent' : 'text-ink-muted'}>ForceToMono: {mono === null ? '?' : mono ? 'oui' : 'non'}</span>
        {clip.warnings.map((warning) => (
          <span key={warning} className="text-accent">
            {warning}
          </span>
        ))}
      </div>
      <div className="text-xs">
        <p className="text-ink-muted">Référencé par ({clip.referenced_by.length})</p>
        <ul className="font-mono break-all">
          {clip.referenced_by.map((path) => (
            <li key={path}>{path}</li>
          ))}
        </ul>
      </div>
      <div>
        <AgentRefActions reference={{ path: clip.path, guid: clip.guid, detail, command: depsCommand(clip.path) }} />
      </div>
    </section>
  )
}

function ClipList({ clips, initial }: { clips: AudioClip[]; initial: string | null }) {
  const [search, setSearch] = useState('')
  const [selected, setSelected] = useState<string | null>(initial)
  const shown = useMemo(() => {
    const needle = search.trim().toLowerCase()
    return clips.filter((clip) => !needle || clip.path.toLowerCase().includes(needle))
  }, [clips, search])
  const current = clips.find((clip) => clip.path === selected)
  return (
    <div className="grid gap-4 @3xl:grid-cols-[1fr_2fr]">
      <section className={CARD} aria-label="Clips audio">
        <h2 className={H2}>Clips ({shown.length})</h2>
        <TextInput className="mb-2 w-full" aria-label="Recherche" placeholder="Rechercher un clip" value={search} onChange={(event) => setSearch(event.target.value)} />
        <ul className="flex max-h-[32rem] flex-col gap-1 overflow-auto">
          {shown.map((clip) => (
            <li key={clip.path}>
              <Button variant="bare" aria-current={clip.path === selected} className="w-full rounded px-1 py-1 text-left hover:bg-raised aria-[current=true]:bg-raised" onClick={() => setSelected(clip.path)}>
                <span className="block break-all font-mono text-xs">{clip.path}</span>
                <span className="text-[11px] text-ink-faint">
                  {clip.extension} · {formatBytes(clip.size_bytes)}
                  {clip.warnings.length ? <span className="ml-2 text-accent">{clip.warnings.length} warning</span> : null}
                </span>
              </Button>
            </li>
          ))}
        </ul>
      </section>
      {current ? <Player key={current.path} clip={current} /> : <p className="text-sm text-ink-muted">Choisis un clip.</p>}
    </div>
  )
}

/** Audio clips: `.meta` audit, incoming references, waveform and a Web Audio player. */
export function UnityAudioTab({ initial = null }: { initial?: string | null }) {
  const query = useUnityAudio()
  return (
    <Async query={query} what="Clips audio du projet Unity">
      {(clips) => <ClipList clips={clips} initial={initial} />}
    </Async>
  )
}

/** One clip: waveform, `.meta` audit and player (a chat card). */
export function UnityAudioClip({ path }: { path: string }) {
  const query = useUnityAudio()
  return (
    <Async query={query} what="Clips audio du projet Unity">
      {(clips) => {
        const clip = clips.find((item) => item.path === path)
        return clip ? <Player key={clip.path} clip={clip} /> : <p className="text-sm text-ink-muted">Clip introuvable : <span className="break-all font-mono text-xs">{path}</span></p>
      }}
    </Async>
  )
}
