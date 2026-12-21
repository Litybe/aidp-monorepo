import { useEffect, useMemo, useRef, useState } from 'react'
import { Async } from '../../components/Async'
import { useActiveProjectParam } from '../../components/ProjectSelector'
import { BUTTON, CARD, H2, INPUT } from '../../components/ui/classes'
import { AgentRefActions, depsCommand } from './AgentRefActions'
import type { SpriteInfo } from './inspectTypes'
import { renderLit, sobelNormalMap, type LightMode, type LightParams } from './lightLab'
import { assetStem, fetchUnityFile, formatBytes, useUnitySprites } from './queries'

const MAX_SIDE = 512
const MODES: Array<[LightMode, string]> = [
  ['lit', 'Lit'],
  ['split', 'Split'],
  ['normal', 'Normal'],
  ['albedo', 'Albedo'],
]
const DEFAULTS: LightParams = { x: 0, y: 0, second: false, color: '#ffe9c4', intensity: 1.2, z: 0.4, normalStrength: 1, ambient: 0.25, specular: 0.4, flipY: false }

type Badge = { label: string; tone: string }

function normalBadges(sprite: SpriteInfo): Badge[] {
  if (!sprite.normal_map_path) return [{ label: 'Manquante', tone: 'text-err' }]
  const badges: Badge[] = [sprite.normal_map_linked_in_meta ? { label: 'Meta OK', tone: 'text-ok' } : { label: 'Convention _n', tone: 'text-accent' }]
  if (sprite.normal_map_type_ok === false) badges.push({ label: 'Type != NormalMap', tone: 'text-err' })
  return badges
}

async function loadPixels(project: string | null, path: string, size?: { width: number; height: number }, signal?: AbortSignal): Promise<ImageData> {
  const bitmap = await createImageBitmap(await fetchUnityFile(project, path, signal))
  const scale = size ? 1 : Math.min(1, MAX_SIDE / Math.max(bitmap.width, bitmap.height))
  const width = size?.width ?? Math.max(1, Math.round(bitmap.width * scale))
  const height = size?.height ?? Math.max(1, Math.round(bitmap.height * scale))
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const context = canvas.getContext('2d', { willReadFrequently: true })
  if (!context) throw new Error('Canvas indisponible')
  context.imageSmoothingEnabled = false
  context.drawImage(bitmap, 0, 0, width, height)
  bitmap.close()
  return context.getImageData(0, 0, width, height)
}

function Slider({ label, value, min, max, step, onChange }: { label: string; value: number; min: number; max: number; step: number; onChange: (value: number) => void }) {
  return (
    <label className="flex items-center gap-2 text-xs">
      <span className="w-24 text-ink-muted">{label}</span>
      <input type="range" className="flex-1" min={min} max={max} step={step} value={value} onChange={(event) => onChange(Number(event.target.value))} />
      <span className="w-10 text-right tabular-nums">{value}</span>
    </label>
  )
}

function Lab({ sprite }: { sprite: SpriteInfo }) {
  const { project } = useActiveProjectParam()
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const [pixels, setPixels] = useState<{ albedo: ImageData; normal: ImageData; generated: boolean } | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [mode, setMode] = useState<LightMode>('lit')
  const [params, setParams] = useState<LightParams>(DEFAULTS)

  useEffect(() => {
    const controller = new AbortController()
    void (async () => {
      try {
        const albedo = await loadPixels(project, sprite.path, undefined, controller.signal)
        const normalPath = sprite.normal_map_path
        const normal = normalPath ? await loadPixels(project, normalPath, albedo, controller.signal) : sobelNormalMap(albedo)
        if (controller.signal.aborted) return
        setPixels({ albedo, normal, generated: !normalPath })
        setParams((current) => ({ ...current, x: albedo.width / 2, y: albedo.height / 3 }))
      } catch (failure) {
        if (!controller.signal.aborted) setError(failure instanceof Error ? failure.message : 'Chargement impossible')
      }
    })()
    return () => controller.abort()
  }, [project, sprite.path, sprite.normal_map_path])

  useEffect(() => {
    const canvas = canvasRef.current
    const context = canvas?.getContext('2d')
    if (!canvas || !context || !pixels) return
    const { albedo, normal } = pixels
    canvas.width = albedo.width
    canvas.height = albedo.height
    let image: ImageData = albedo
    if (mode === 'normal') image = normal
    if (mode === 'lit' || mode === 'split') {
      image = new ImageData(albedo.width, albedo.height)
      renderLit(albedo, normal, params, image)
      if (mode === 'split') {
        const half = Math.floor(albedo.width / 2)
        for (let y = 0; y < albedo.height; y++) {
          const start = (y * albedo.width + half) * 4
          image.data.set(albedo.data.subarray(start, (y + 1) * albedo.width * 4), start)
        }
      }
    }
    context.putImageData(image, 0, 0)
  }, [pixels, mode, params])

  const move = (event: React.PointerEvent<HTMLCanvasElement>) => {
    if (!pixels) return
    const rect = event.currentTarget.getBoundingClientRect()
    const x = ((event.clientX - rect.left) / rect.width) * pixels.albedo.width
    const y = ((event.clientY - rect.top) / rect.height) * pixels.albedo.height
    setParams((current) => ({ ...current, x, y }))
  }
  const set = <K extends keyof LightParams>(key: K, value: LightParams[K]) => setParams((current) => ({ ...current, [key]: value }))
  const download = () => {
    if (!pixels) return
    const canvas = document.createElement('canvas')
    canvas.width = pixels.normal.width
    canvas.height = pixels.normal.height
    canvas.getContext('2d')?.putImageData(pixels.normal, 0, 0)
    canvas.toBlob((blob) => {
      if (!blob) return
      const link = document.createElement('a')
      link.href = URL.createObjectURL(blob)
      link.download = `${assetStem(sprite.path)}_n.png`
      link.click()
      URL.revokeObjectURL(link.href)
    }, 'image/png')
  }
  const detail = `normal map: ${normalBadges(sprite).map((badge) => badge.label).join(', ')}; PPU ${sprite.ppu ?? '?'}, filter ${sprite.filter_mode ?? '?'}`

  return (
    <section className={`${CARD} flex flex-col gap-3`} aria-label="Light Lab">
      <h2 className={H2}>{sprite.path}</h2>
      {error ? <p role="alert" className="text-err">{error}</p> : null}
      {!pixels && !error ? <p className="text-ink-muted">Chargement…</p> : null}
      <canvas ref={canvasRef} className="max-h-[28rem] w-full cursor-crosshair rounded border border-line bg-raised object-contain [image-rendering:pixelated]" onPointerMove={move} aria-label="Rendu normal map" />
      {pixels?.generated ? <p className="text-xs text-accent">Normal map absente: générée depuis l&apos;albedo (Sobel).</p> : null}
      <div className="flex flex-wrap items-center gap-2">
        {MODES.map(([value, label]) => (
          <button key={value} type="button" aria-pressed={mode === value} className={`${BUTTON} px-2 py-0.5 text-xs aria-pressed:bg-raised`} onClick={() => setMode(value)}>
            {label}
          </button>
        ))}
        <label className="flex items-center gap-1 text-xs">
          <input type="checkbox" checked={params.second} onChange={(event) => set('second', event.target.checked)} /> Light 2
        </label>
        <label className="flex items-center gap-1 text-xs">
          <input type="checkbox" checked={params.flipY} onChange={(event) => set('flipY', event.target.checked)} /> Flip Y
        </label>
        <label className="flex items-center gap-1 text-xs">
          Couleur <input type="color" value={params.color} onChange={(event) => set('color', event.target.value)} />
        </label>
      </div>
      <div className="grid gap-1 @lg:grid-cols-2 @lg:gap-x-6">
        <Slider label="Intensité" value={params.intensity} min={0} max={3} step={0.05} onChange={(value) => set('intensity', value)} />
        <Slider label="Hauteur Z" value={params.z} min={0.05} max={1.5} step={0.05} onChange={(value) => set('z', value)} />
        <Slider label="Force normal" value={params.normalStrength} min={0} max={3} step={0.05} onChange={(value) => set('normalStrength', value)} />
        <Slider label="Ambiante" value={params.ambient} min={0} max={1} step={0.05} onChange={(value) => set('ambient', value)} />
        <Slider label="Spéculaire" value={params.specular} min={0} max={2} step={0.05} onChange={(value) => set('specular', value)} />
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {pixels?.generated ? (
          <button type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} onClick={download}>
            Télécharger {assetStem(sprite.path)}_n.png
          </button>
        ) : null}
        <AgentRefActions reference={{ path: sprite.path, guid: sprite.guid, detail, command: depsCommand(sprite.path) }} />
      </div>
    </section>
  )
}

/** Sprites with their normal map status, and a live 2D normal-map lighting preview. */
export function UnityLightLabTab({ initial = null }: { initial?: string | null }) {
  const query = useUnitySprites()
  const [search, setSearch] = useState('')
  const [selected, setSelected] = useState<string | null>(initial)
  return (
    <Async query={query} what="Sprites du projet Unity">
      {(sprites) => (
        <SpriteList sprites={sprites} search={search} onSearch={setSearch} selected={selected} onSelect={setSelected} />
      )}
    </Async>
  )
}

/** The live normal-map lighting of one sprite (a chat card). */
export function UnitySpriteLab({ path }: { path: string }) {
  const query = useUnitySprites()
  return (
    <Async query={query} what="Sprites du projet Unity">
      {(sprites) => {
        const sprite = sprites.find((item) => item.path === path)
        return sprite ? <Lab key={sprite.path} sprite={sprite} /> : <p className="text-sm text-ink-muted">Sprite introuvable : <span className="break-all font-mono text-xs">{path}</span></p>
      }}
    </Async>
  )
}

type NormalFilter = 'all' | 'with' | 'without'

function SpriteList({ sprites, search, onSearch, selected, onSelect }: { sprites: SpriteInfo[]; search: string; onSearch: (value: string) => void; selected: string | null; onSelect: (path: string) => void }) {
  const [filter, setFilter] = useState<NormalFilter>('all')
  const shown = useMemo(() => {
    const needle = search.trim().toLowerCase()
    return sprites.filter(
      (sprite) =>
        (!needle || sprite.path.toLowerCase().includes(needle)) &&
        (filter === 'all' || (filter === 'with') === (sprite.normal_map_path !== null)),
    )
  }, [sprites, search, filter])
  const current = sprites.find((sprite) => sprite.path === selected)
  return (
    <div className="grid gap-4 @3xl:grid-cols-[1fr_2fr]">
      <section className={CARD} aria-label="Sprites">
        <h2 className={H2}>Sprites ({shown.length})</h2>
        <input className={`${INPUT} mb-2 w-full`} aria-label="Recherche" placeholder="Rechercher un sprite" value={search} onChange={(event) => onSearch(event.target.value)} />
        <div role="group" aria-label="Filtre normal map" className="mb-2 flex gap-1">
          {(
            [
              ['all', 'Tous'],
              ['with', 'Avec normal'],
              ['without', 'Sans normal'],
            ] as const
          ).map(([value, label]) => (
            <button key={value} type="button" aria-pressed={filter === value} className={`${BUTTON} px-2 py-0.5 text-xs aria-pressed:bg-raised`} onClick={() => setFilter(value)}>
              {label}
            </button>
          ))}
        </div>
        <ul className="flex max-h-[32rem] flex-col gap-1 overflow-auto">
          {shown.map((sprite) => (
            <li key={sprite.path}>
              <button type="button" aria-current={sprite.path === selected} className="w-full rounded px-1 py-1 text-left hover:bg-raised aria-[current=true]:bg-raised" onClick={() => onSelect(sprite.path)}>
                <span className="block break-all font-mono text-xs">{sprite.path}</span>
                <span className="flex flex-wrap gap-2 text-[11px]">
                  {normalBadges(sprite).map((badge) => (
                    <span key={badge.label} className={badge.tone}>
                      {badge.label}
                    </span>
                  ))}
                  <span className="text-ink-faint">{formatBytes(sprite.size_bytes)}</span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      </section>
      {current ? <Lab key={current.path} sprite={current} /> : <p className="text-sm text-ink-muted">Choisis un sprite.</p>}
    </div>
  )
}
