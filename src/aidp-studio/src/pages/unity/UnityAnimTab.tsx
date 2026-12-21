import { useEffect, useMemo, useRef, useState } from 'react'
import { Async } from '../../components/Async'
import { BUTTON, CARD, H2, INPUT, SELECT } from '../../components/ui/classes'
import { AgentRefActions } from './AgentRefActions'
import type { AnimDetail, AnimFrame, AnimSummary } from './inspectTypes'
import { advanceTime, colliderBoxesAt, curveValueAt, frameAt, neighbourFrame, unityRectToCanvas } from './prefabAnim'
import { useUnityAnim, useUnityAnims } from './queries'
import { useUnityImages } from './useUnityImages'

const CANVAS_SIZE = 320
const SPEEDS = [0.25, 0.5, 1, 1.5, 2]
const ZOOMS = [1, 2, 3, 4, 6, 8]
const ONION_PREVIOUS = 'rgba(239,68,68,0.9)'
const ONION_NEXT = 'rgba(34,211,238,0.9)'

function drawChecker(ctx: CanvasRenderingContext2D) {
  for (let y = 0; y < CANVAS_SIZE; y += 16) {
    for (let x = 0; x < CANVAS_SIZE; x += 16) {
      ctx.fillStyle = (x + y) % 32 === 0 ? '#3f3f46' : '#52525b'
      ctx.fillRect(x, y, 16, 16)
    }
  }
}

function tinted(image: ImageBitmap, frame: AnimFrame, color: string): HTMLCanvasElement | null {
  const slice = frame.rect ? unityRectToCanvas(frame.rect, image.height) : { sx: 0, sy: 0, sw: image.width, sh: image.height }
  const canvas = document.createElement('canvas')
  canvas.width = slice.sw
  canvas.height = slice.sh
  const ctx = canvas.getContext('2d')
  if (!ctx) return null
  ctx.drawImage(image, slice.sx, slice.sy, slice.sw, slice.sh, 0, 0, slice.sw, slice.sh)
  ctx.globalCompositeOperation = 'source-atop'
  ctx.fillStyle = color
  ctx.fillRect(0, 0, slice.sw, slice.sh)
  return canvas
}

function placement(frame: AnimFrame, image: ImageBitmap, zoom: number) {
  const width = (frame.rect?.width ?? image.width) * zoom
  const height = (frame.rect?.height ?? image.height) * zoom
  return { width, height, left: CANVAS_SIZE / 2 - frame.pivot[0] * width, top: CANVAS_SIZE / 2 - (1 - frame.pivot[1]) * height }
}

interface PlayerOptions {
  zoom: number
  onion: boolean
  pivot: boolean
  hitbox: boolean
  loop: boolean
}

function drawFrame(ctx: CanvasRenderingContext2D, detail: AnimDetail, index: number, time: number, images: Map<string, ImageBitmap>, options: PlayerOptions) {
  ctx.imageSmoothingEnabled = false
  drawChecker(ctx)
  const draw = (frame: AnimFrame | undefined, alpha: number, color?: string) => {
    const image = frame?.texture_path ? images.get(frame.texture_path) : undefined
    if (!frame || !image) return
    const { width, height, left, top } = placement(frame, image, options.zoom)
    ctx.globalAlpha = alpha
    if (color) {
      const layer = tinted(image, frame, color)
      if (layer) ctx.drawImage(layer, left, top, width, height)
    } else {
      const slice = frame.rect ? unityRectToCanvas(frame.rect, image.height) : { sx: 0, sy: 0, sw: image.width, sh: image.height }
      ctx.drawImage(image, slice.sx, slice.sy, slice.sw, slice.sh, left, top, width, height)
    }
    ctx.globalAlpha = 1
  }
  if (options.onion) {
    const before = neighbourFrame(index, detail.frames.length, -1, options.loop)
    const after = neighbourFrame(index, detail.frames.length, 1, options.loop)
    draw(before === null ? undefined : detail.frames[before], 0.45, ONION_PREVIOUS)
    draw(after === null ? undefined : detail.frames[after], 0.45, ONION_NEXT)
  }
  const current = detail.frames[index]
  draw(current, 1)
  const center = CANVAS_SIZE / 2
  if (options.pivot) {
    ctx.strokeStyle = '#facc15'
    ctx.beginPath()
    ctx.moveTo(center - 8, center)
    ctx.lineTo(center + 8, center)
    ctx.moveTo(center, center - 8)
    ctx.lineTo(center, center + 8)
    ctx.stroke()
  }
  if (options.hitbox) {
    const scale = (current?.pixels_per_unit ?? 100) * options.zoom
    ctx.strokeStyle = '#22c55e'
    for (const box of colliderBoxesAt(detail.collider_curves, time)) {
      if (!box.enabled) continue
      ctx.strokeRect(center + (box.offset[0] - box.size[0] / 2) * scale, center - (box.offset[1] + box.size[1] / 2) * scale, box.size[0] * scale, box.size[1] * scale)
    }
  }
}

function Timeline({ detail, time, duration, onSeek, onPickEvent }: { detail: AnimDetail; time: number; duration: number; onSeek: (time: number) => void; onPickEvent: (index: number) => void }) {
  const percent = (t: number) => `${duration > 0 ? Math.min(100, (t / duration) * 100) : 0}%`
  return (
    <div className="flex flex-col gap-1" aria-label="Timeline">
      <div className="relative h-4 rounded bg-raised">
        {detail.frames.map((frame) => (
          <span key={frame.frame_index} style={{ left: percent(frame.time) }} className="absolute top-0 h-4 w-px bg-ink-faint" />
        ))}
        <span style={{ left: percent(time) }} className="absolute top-0 h-4 w-0.5 bg-accent" />
      </div>
      <input type="range" aria-label="Scrubber" min={0} max={Math.max(duration, 0.001)} step={0.001} value={Math.min(time, duration)} onChange={(event) => onSeek(Number(event.target.value))} />
      <div className="relative h-5 rounded bg-raised" aria-label="Événements">
        {detail.events.map((event, index) => (
          <button key={index} type="button" title={event.function_name} style={{ left: percent(event.time) }} className="absolute top-0 h-5 w-2 -translate-x-1/2 rounded-sm bg-amber-500" onClick={() => onPickEvent(index)} />
        ))}
      </div>
      {detail.collider_curves.map((curve) => {
        const last = curve.keys[curve.keys.length - 1]
        const values = curve.keys.map((key) => key[1])
        const [min, max] = [Math.min(...values), Math.max(...values)]
        const points = curve.keys.map(([t, v]) => `${duration > 0 ? (t / duration) * 100 : 0},${max === min ? 8 : 16 - ((v - min) / (max - min)) * 16}`).join(' ')
        return (
          <div key={`${curve.path}:${curve.attribute}`} className="flex items-center gap-2 text-[11px] text-ink-muted">
            <span className="w-40 shrink-0 break-all">{curve.path || '/'} · {curve.attribute}</span>
            <svg viewBox="0 0 100 16" preserveAspectRatio="none" className="h-4 flex-1 rounded bg-raised">
              <polyline fill="none" stroke="#22c55e" strokeWidth="1" vectorEffect="non-scaling-stroke" points={points} />
            </svg>
            <span>{(curveValueAt(curve.keys, time) ?? last?.[1] ?? 0).toFixed(2)}</span>
          </div>
        )
      })}
    </div>
  )
}

function Player({ detail }: { detail: AnimDetail }) {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const images = useUnityImages(detail.frames.flatMap((frame) => (frame.texture_path ? [frame.texture_path] : [])))
  const duration = detail.duration_sec > 0 ? detail.duration_sec : (detail.frames[detail.frames.length - 1]?.time ?? 0) + 1 / Math.max(1, detail.sample_rate)
  const [time, setTime] = useState(0)
  const [playing, setPlaying] = useState(false)
  const [speed, setSpeed] = useState(1)
  const [zoom, setZoom] = useState(4)
  const [loop, setLoop] = useState(detail.loop_time)
  const timeRef = useRef(0)
  const seek = (value: number) => {
    timeRef.current = value
    setTime(value)
  }
  const [onion, setOnion] = useState(false)
  const [pivot, setPivot] = useState(true)
  const [hitbox, setHitbox] = useState(true)
  const [picked, setPicked] = useState<number | null>(null)
  const index = frameAt(detail.frames, time)
  useEffect(() => {
    if (!playing) return
    let last = performance.now()
    let handle = 0
    const tick = (now: number) => {
      const step = advanceTime(timeRef.current, (now - last) / 1000, speed, duration, loop)
      last = now
      seek(step.time)
      if (step.ended) setPlaying(false)
      else handle = requestAnimationFrame(tick)
    }
    handle = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(handle)
  }, [playing, speed, duration, loop])
  useEffect(() => {
    const ctx = canvasRef.current?.getContext('2d')
    if (ctx) drawFrame(ctx, detail, index, time, images, { zoom, onion, pivot, hitbox, loop })
  }, [detail, index, time, images, zoom, onion, pivot, hitbox, loop])
  const step = (direction: -1 | 1) => {
    const next = neighbourFrame(index, detail.frames.length, direction, true)
    if (next !== null) seek(detail.frames[next]?.time ?? 0)
    setPlaying(false)
  }
  const frame = detail.frames[index]
  const event = picked === null ? null : detail.events[picked]
  return (
    <section className={`${CARD} flex flex-col gap-3`} aria-label="Lecteur">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className={H2}>{detail.name || detail.path}</h2>
        <AgentRefActions
          reference={{ path: detail.path, guid: detail.guid, detail: `clip ${detail.name}, frame ${index}${frame ? ` (${frame.sprite_name ?? frame.file_id}) à ${frame.time.toFixed(3)} s` : ''}`, command: `aidp unity anim --project . --path ${detail.path}` }}
        />
      </div>
      <canvas ref={canvasRef} width={CANVAS_SIZE} height={CANVAS_SIZE} aria-label="Aperçu animation" className="mx-auto w-80 max-w-full rounded border border-line [image-rendering:pixelated]" />
      <div className="flex flex-wrap items-center gap-2 text-xs">
        <button type="button" className={`${BUTTON} px-2 py-0.5`} onClick={() => step(-1)}>
          ⏮ Préc.
        </button>
        <button type="button" className={`${BUTTON} px-2 py-0.5`} onClick={() => setPlaying((value) => !value)}>
          {playing ? '⏸ Pause' : '▶ Play'}
        </button>
        <button type="button" className={`${BUTTON} px-2 py-0.5`} onClick={() => step(1)}>
          Suiv. ⏭
        </button>
        <select className={`${SELECT} py-0.5`} aria-label="Vitesse" value={speed} onChange={(e) => setSpeed(Number(e.target.value))}>
          {SPEEDS.map((value) => (
            <option key={value} value={value}>{`${value}x`}</option>
          ))}
        </select>
        <select className={`${SELECT} py-0.5`} aria-label="Zoom" value={zoom} onChange={(e) => setZoom(Number(e.target.value))}>
          {ZOOMS.map((value) => (
            <option key={value} value={value}>{`zoom ${value}x`}</option>
          ))}
        </select>
        {(
          [
            ['Loop', loop, setLoop],
            ['Onion Skin', onion, setOnion],
            ['Pivot', pivot, setPivot],
            ['Hitbox', hitbox, setHitbox],
          ] as const
        ).map(([label, value, set]) => (
          <label key={label} className="flex items-center gap-1">
            <input type="checkbox" checked={value} onChange={(e) => set(e.target.checked)} />
            {label}
          </label>
        ))}
      </div>
      <p className="font-mono text-xs text-ink-muted">
        frame {index + 1}/{detail.frames.length} · {time.toFixed(3)} s / {duration.toFixed(3)} s · {frame?.sprite_name ?? frame?.file_id ?? '—'}
        {frame && !frame.rect ? ' · sprite entier' : ''}
      </p>
      <Timeline detail={detail} time={time} duration={duration} onSeek={(value) => { setPlaying(false); seek(value) }} onPickEvent={(i) => { setPicked(i); seek(detail.events[i]?.time ?? 0) }} />
      {event ? (
        <p className="rounded border border-line bg-raised p-2 font-mono text-xs" role="status">
          {event.function_name}({event.string_param ? `"${event.string_param}"` : ''}{event.int_param ? ` int=${event.int_param}` : ''}{event.float_param ? ` float=${event.float_param}` : ''}) @ {event.time.toFixed(3)} s
        </p>
      ) : null}
    </section>
  )
}

function AnimList({ anims, selected, onSelect }: { anims: AnimSummary[]; selected: string | null; onSelect: (path: string) => void }) {
  const [search, setSearch] = useState('')
  const shown = useMemo(() => {
    const needle = search.trim().toLowerCase()
    return anims.filter((anim) => !needle || anim.path.toLowerCase().includes(needle) || anim.name.toLowerCase().includes(needle))
  }, [anims, search])
  return (
    <section className={CARD} aria-label="Animations">
      <h2 className={H2}>Animations ({shown.length})</h2>
      <input className={`${INPUT} mb-2 w-full`} aria-label="Recherche" placeholder="Rechercher une animation" value={search} onChange={(event) => setSearch(event.target.value)} />
      <ul className="flex max-h-[36rem] flex-col gap-1 overflow-auto">
        {shown.map((anim) => (
          <li key={anim.path}>
            <button type="button" aria-current={anim.path === selected} className="w-full rounded px-1 py-1 text-left hover:bg-raised aria-[current=true]:bg-raised" onClick={() => onSelect(anim.path)}>
              <span className="block break-all font-mono text-xs">{anim.path}</span>
              <span className="flex flex-wrap gap-2 text-[11px] text-ink-muted">
                <span>{anim.frame_count} frames</span>
                <span>{anim.sample_rate} FPS</span>
                {anim.loop_time ? <span>loop</span> : null}
                {anim.event_count > 0 ? <span className="text-amber-500">{anim.event_count} events</span> : null}
                {anim.collider_curve_count > 0 ? <span className="text-ok">{anim.collider_curve_count} hitbox</span> : null}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  )
}

/** One animation clip: player, timeline and events (also a chat card). */
export function UnityAnimDetail({ path }: { path: string }) {
  const query = useUnityAnim(path)
  return (
    <Async query={query} what="Animation Unity">
      {(detail) => <Player key={detail.path} detail={detail} />}
    </Async>
  )
}

export function UnityAnimTab({ initial = null }: { initial?: string | null }) {
  const query = useUnityAnims()
  const [selected, setSelected] = useState<string | null>(initial)
  return (
    <Async query={query} what="Animations du projet Unity">
      {(anims) => (
        <div className="grid gap-4 @3xl:grid-cols-[1fr_2fr]">
          <AnimList anims={anims} selected={selected} onSelect={setSelected} />
          {selected ? <UnityAnimDetail path={selected} /> : <p className="text-sm text-ink-muted">Choisis une animation.</p>}
        </div>
      )}
    </Async>
  )
}
