import { useState } from 'react'
import { Async } from '../../components/Async'
import { useActiveProjectParam } from '../../components/ProjectSelector'
import { BUTTON, BUTTON_PRIMARY, CARD, H2, INPUT, SELECT } from '../../components/ui/classes'
import { AgentRefActions } from './AgentRefActions'
import { FileTree } from './FileTree'
import type { PaletteReport, SpritePalette } from './inspectTypes'
import { parsePaletteInput } from './paletteBuild'
import { unityFileUrl, useUnityPalette } from './queries'
import type { PaletteParams } from './queries'

type Filter = 'all' | 'alpha' | 'off'
const COMMAND = 'aidp unity palette --project .'
const TOP_USED = 16

function Kpi({ label, value, detail, tone = '' }: { label: string; value: string | number; detail?: string | undefined; tone?: string }) {
  return (
    <div className={CARD}>
      <p className="text-xs text-ink-muted">{label}</p>
      <p className={`text-xl font-semibold ${tone}`}>{value}</p>
      {detail ? <p className="text-[11px] text-ink-muted">{detail}</p> : null}
    </div>
  )
}

function Swatch({ hex, title }: { hex: string; title?: string }) {
  return <span className="inline-block h-4 w-4 rounded-sm border border-line-strong" style={{ backgroundColor: hex }} title={title ?? hex} aria-label={hex} />
}

function spriteDetail(sprite: SpritePalette): string {
  return `${sprite.partial_alpha_pixels} px alpha partiel, ${sprite.off_palette_pixels} px hors-palette ${sprite.off_palette_samples.join(' ')}`.trim()
}

function Body({ report, applied, onApply }: { report: PaletteReport; applied: PaletteParams; onApply: (params: PaletteParams) => void }) {
  const { project } = useActiveProjectParam()
  const [text, setText] = useState(applied.palette.split(',').filter(Boolean).join(', '))
  const [tolerance, setTolerance] = useState(applied.tolerance)
  const [filter, setFilter] = useState<Filter>('all')
  const [filteredCount, setFilteredCount] = useState<number | null>(null)
  const parsed = parsePaletteInput(text)
  const { summary } = report
  const shown = report.sprites.filter((s) => (filter === 'alpha' ? s.partial_alpha_pixels > 0 : filter === 'off' ? s.off_palette_pixels > 0 : true))
  const analyse = () => {
    if (parsed.invalid.length === 0) onApply({ palette: parsed.colors.join(','), file: parsed.colors.length > 0 ? '' : applied.file, tolerance })
  }
  return (
    <div className="flex flex-col gap-4">
      <section className={`${CARD} flex flex-col gap-3`} aria-label="Palette">
        <h2 className={H2}>Palette ({report.mode === 'extracted' ? 'extraite' : report.mode === 'file' ? 'fichier' : 'personnalisée'})</h2>
        {report.palette_sources.length > 0 ? (
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <span className="text-ink-muted">Sources détectées :</span>
            {report.palette_sources.map((source) => (
              <button key={source.path} type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} aria-pressed={applied.file === source.path} onClick={() => onApply({ palette: '', file: source.path, tolerance })}>
                {source.name} ({source.color_count})
              </button>
            ))}
          </div>
        ) : null}
        <div className="flex flex-wrap gap-1" aria-label="Couleurs dominantes">
          {report.dominant_colors.map((c) => <Swatch key={c.hex} hex={c.hex} title={`${c.hex} · ${c.pixel_count} px · ${c.sprite_count} sprites`} />)}
        </div>
        <textarea className={`${INPUT} h-20 font-mono text-xs`} aria-label="Palette canonique" placeholder="#111111, #ffffff, ..." value={text} onChange={(e) => setText(e.target.value)} />
        {parsed.invalid.length > 0 ? <p role="alert" className="text-xs text-err">Couleurs invalides : {parsed.invalid.join(', ')}</p> : null}
        <div className="flex flex-wrap items-center gap-3 text-xs">
          <button type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} onClick={() => setText(report.dominant_colors.slice(0, TOP_USED).map((c) => c.hex).join(', '))}>Utiliser top 16 dominantes</button>
          <label className="flex items-center gap-2">
            Tolérance RGB (0-32) : {tolerance}
            <input type="range" min={0} max={32} value={tolerance} onChange={(e) => setTolerance(Number(e.target.value))} />
          </label>
          <button type="button" className={`${BUTTON_PRIMARY} px-3 py-1 text-xs`} onClick={analyse}>Analyser</button>
        </div>
      </section>
      <div className="grid gap-3 @sm:grid-cols-2 @3xl:grid-cols-4">
        <Kpi label="Sprites scannés" value={summary.sprites_scanned} detail={summary.sprites_skipped > 0 ? `${summary.sprites_skipped} ignorés` : undefined} />
        <Kpi label="Alpha partiel" value={summary.sprites_with_partial_alpha} detail={`${summary.total_partial_alpha_pixels} px`} tone={summary.sprites_with_partial_alpha > 0 ? 'text-amber-500' : ''} />
        <Kpi label="Hors-palette" value={summary.sprites_with_off_palette} detail={`${summary.total_off_palette_pixels} px`} tone={summary.sprites_with_off_palette > 0 ? 'text-err' : ''} />
        <Kpi label="Couleurs uniques" value={summary.total_unique_colors} />
      </div>
      <section className={CARD} aria-label="Sprites">
        <div className="mb-2 flex flex-wrap items-center gap-2">
          <h2 className="text-sm font-semibold">Sprites ({filteredCount ?? shown.length})</h2>
          <select className={`${SELECT} py-0.5 text-xs`} aria-label="Filtrer les sprites" value={filter} onChange={(e) => setFilter(e.target.value as Filter)}>
            <option value="all">Tous</option>
            <option value="alpha">Alpha partiel</option>
            <option value="off">Hors-palette</option>
          </select>
        </div>
        <FileTree
          items={shown}
          storageKey="palette"
          ariaLabel="Arbre des sprites palette"
          searchPlaceholder="Rechercher un sprite"
          emptyMessage="Aucun sprite."
          primaryHeader="Sprite"
          onFilteredCountChange={setFilteredCount}
          gridTemplateColumns="minmax(180px,1fr) 56px 92px 84px 92px auto"
          renderBadges={(sprite) => (
            <span className="flex items-center gap-1.5 text-[10px] text-ink-muted tabular-nums">
              <span>{sprite.width}×{sprite.height}</span>
              <span>{sprite.unique_colors}c</span>
            </span>
          )}
          columns={[
            {
              key: 'thumb',
              label: '',
              renderFile: (sprite) => (
                <img src={unityFileUrl(project, sprite.path)} alt="" loading="lazy" className="h-8 w-8 rounded border border-line bg-raised object-contain [image-rendering:pixelated]" />
              ),
            },
            {
              key: 'alpha',
              label: 'Alpha',
              headerClassName: 'text-right',
              className: 'text-right tabular-nums whitespace-nowrap',
              renderFile: (sprite) => (
                <span className={sprite.partial_alpha_pixels > 0 ? 'text-accent' : 'text-ink-muted'}>{sprite.partial_alpha_pixels}</span>
              ),
            },
            {
              key: 'off',
              label: 'Hors-pal.',
              headerClassName: 'text-right',
              className: 'text-right tabular-nums whitespace-nowrap',
              renderFile: (sprite) => (
                <span className={sprite.off_palette_pixels > 0 ? 'text-err' : 'text-ink-muted'}>{sprite.off_palette_pixels}</span>
              ),
            },
            {
              key: 'samples',
              label: 'Échant.',
              renderFile: (sprite) => (
                <span className="flex gap-1">{sprite.off_palette_samples.map((hex) => <Swatch key={hex} hex={hex} />)}</span>
              ),
            },
            {
              key: 'actions',
              label: '',
              className: 'whitespace-nowrap',
              renderFile: (sprite) => (
                <AgentRefActions reference={{ path: sprite.path, guid: sprite.guid, detail: spriteDetail(sprite), command: COMMAND }} />
              ),
            },
          ]}
        />
      </section>
    </div>
  )
}

export function UnityPaletteTab() {
  const [applied, setApplied] = useState<PaletteParams>({ palette: '', file: '', tolerance: 0 })
  const query = useUnityPalette(applied)
  return (
    <Async query={query} what="Palette du projet Unity">
      {(report) => <Body key={`${applied.palette}|${applied.file}|${applied.tolerance}`} report={report} applied={applied} onApply={setApplied} />}
    </Async>
  )
}
