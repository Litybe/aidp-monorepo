import { useEffect, useMemo, useState } from 'react'
import { ImageLightbox } from '../../components/ImageLightbox'
import { Icon } from '../../components/ui/Icon'
import { SBTN_GHOST, SBTN_ICON } from '../../components/ui/classes'
import { RENDER_MAX_CHARS } from './mathRender'

const SVG_NS = 'http://www.w3.org/2000/svg'

export function download(text: string, name: string, type = 'text/plain;charset=utf-8'): void {
  const url = URL.createObjectURL(new Blob([text], { type }))
  const link = document.createElement('a')
  link.href = url
  link.download = name
  link.click()
  window.setTimeout(() => URL.revokeObjectURL(url), 0)
}

type Mermaid = typeof import('mermaid').default
let mermaidPromise: Promise<Mermaid> | null = null
const loadMermaid = (): Promise<Mermaid> => (mermaidPromise ??= import('mermaid').then((module) => module.default))

let counter = 0

/** Mermaid → SVG text, themed from the active CSS variables and redrawn when `data-theme` flips. null while loading; `failed` on a syntax error. */
function useMermaidSvg(source: string, enabled: boolean): { svg: string | null; failed: boolean } {
  const [state, setState] = useState<{ source: string; svg: string | null; failed: boolean; theme: number } | null>(null)
  const [theme, setTheme] = useState(0)
  useEffect(() => {
    const observer = new MutationObserver(() => setTheme((value) => value + 1))
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
    return () => observer.disconnect()
  }, [])
  useEffect(() => {
    if (!enabled) return
    let live = true
    const id = `aidp-mermaid-${(counter += 1)}`
    const done = (svg: string | null) => {
      document.getElementById(id)?.remove()
      document.getElementById(`d${id}`)?.remove()
      if (live) setState({ source, svg, failed: svg === null, theme })
    }
    loadMermaid()
      .then(async (mermaid) => {
        const css = getComputedStyle(document.documentElement)
        const v = (name: string) => css.getPropertyValue(name).trim() || undefined
        const flow = { useMaxWidth: false, htmlLabels: false }
        mermaid.initialize({
          startOnLoad: false,
          securityLevel: 'strict',
          theme: 'base',
          flowchart: flow,
          sequence: { useMaxWidth: false },
          class: { useMaxWidth: false },
          state: { useMaxWidth: false },
          themeVariables: { background: v('--color-card'), primaryColor: v('--color-raised'), primaryTextColor: v('--color-ink'), primaryBorderColor: v('--color-line'), secondaryColor: v('--color-card'), tertiaryColor: v('--color-card'), lineColor: v('--color-ink-muted'), textColor: v('--color-ink'), noteBkgColor: v('--color-card'), noteTextColor: v('--color-ink'), actorBkg: v('--color-raised'), actorBorder: v('--color-accent'), fontFamily: v('--font-sans') },
        })
        return (await mermaid.render(id, source)).svg
      })
      .then(done, () => done(null))
    return () => {
      live = false
    }
  }, [source, enabled, theme])
  const current = state?.source === source && state.theme === theme ? state : null
  return { svg: current?.svg ?? null, failed: current?.failed ?? false }
}

/** `<svg …>…</svg>` alone (no HTML around it), with a namespace so an `<img>` can draw it; null otherwise. */
function normalizeSvg(text: string): string | null {
  const svg = text.trim()
  if (!/^<svg[\s>]/i.test(svg) || !/<\/svg>$/i.test(svg)) return null
  return /^<svg[^>]*\sxmlns\s*=/i.test(svg) ? svg : svg.replace(/^<svg/i, `<svg xmlns="${SVG_NS}"`)
}

/** Blob URL of an SVG text, revoked when it changes or unmounts. Drawn by an `<img>`: no script can run, no HTML is injected. */
function useSvgUrl(svg: string | null): string | null {
  const [url, setUrl] = useState<string | null>(null)
  useEffect(() => {
    if (svg === null) return
    const next = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }))
    // eslint-disable-next-line react-hooks/set-state-in-effect -- the blob URL is an external resource created here and revoked in the cleanup
    setUrl(next)
    return () => URL.revokeObjectURL(next)
  }, [svg])
  return svg === null ? null : url
}

/** A fenced `mermaid` or `svg` block of a chat answer: preview ⇄ source, copy, download; a `long` finished svg is a folded card. */
export function DiagramBlock({ kind, text, streaming, long }: { kind: 'mermaid' | 'svg'; text: string; streaming: boolean; long: boolean }) {
  const [view, setView] = useState<'preview' | 'source'>('preview')
  const [open, setOpen] = useState(false)
  const [zoom, setZoom] = useState(false)
  const [copied, setCopied] = useState(false)
  const lineCount = text.split('\n').length
  const tooLarge = text.length > RENDER_MAX_CHARS
  const mermaid = useMermaidSvg(text, kind === 'mermaid' && !streaming && !tooLarge)
  const svgText = useMemo(() => (kind === 'svg' ? (tooLarge ? null : normalizeSvg(text)) : mermaid.svg), [kind, text, tooLarge, mermaid.svg])
  const url = useSvgUrl(streaming ? null : svgText)
  const invalid = !streaming && (tooLarge || (kind === 'svg' ? svgText === null : mermaid.failed))
  const artifact = kind === 'svg' && !streaming && long
  const shown = !artifact || open
  useEffect(() => {
    if (!copied) return
    const timer = window.setTimeout(() => setCopied(false), 1500)
    return () => window.clearTimeout(timer)
  }, [copied])
  const preview = !streaming && !invalid && view === 'preview' && url !== null
  const tab = (name: 'preview' | 'source', label: string) => (
    <button type="button" aria-pressed={view === name} className={`${SBTN_GHOST} h-6 px-2 text-xs ${view === name ? 'text-ink' : ''}`} onClick={() => setView(name)}>
      {label}
    </button>
  )
  const asSvg = svgText !== null && !streaming
  return (
    <div className="group rounded-sm border border-line bg-card">
      <div className="flex min-h-7 items-center gap-2 px-2 text-xs text-ink-faint">
        {artifact ? <Icon name="code" size={14} /> : null}
        {artifact ? <span className="min-w-0 truncate font-medium text-ink-soft">{`svg — ${lineCount} lignes`}</span> : null}
        <span className="rounded-xs border border-line px-1 font-mono text-[0.6875rem]">{kind}</span>
        {streaming ? <span>En cours…</span> : null}
        {invalid ? <span>{tooLarge ? 'Trop volumineux — source affichée' : 'Rendu impossible — source affichée'}</span> : null}
        <span className="ml-auto flex items-center gap-0.5">
          {shown && !streaming && !invalid ? (
            <>
              {tab('preview', 'Aperçu')}
              {tab('source', 'Source')}
            </>
          ) : null}
          {artifact ? (
            <button type="button" aria-expanded={open} className={`${SBTN_GHOST} h-6 px-2 text-xs`} onClick={() => setOpen(!open)}>
              {open ? 'Replier' : 'Ouvrir'}
            </button>
          ) : null}
          <button type="button" aria-label={copied ? 'Source copiée' : 'Copier la source'} title="Copier la source" className={`${SBTN_ICON} size-6 pointer-coarse:size-11`} onClick={() => void navigator.clipboard?.writeText(text).then(() => setCopied(true))}>
            <Icon name={copied ? 'check' : 'copy'} size={14} />
          </button>
          <button type="button" aria-label="Télécharger" title="Télécharger" className={`${SBTN_ICON} size-6 pointer-coarse:size-11`} onClick={() => (asSvg ? download(svgText, `${kind}.svg`, 'image/svg+xml;charset=utf-8') : download(text, kind === 'svg' ? 'image.svg' : 'diagram.mmd'))}>
            <Icon name="download" size={14} />
          </button>
        </span>
      </div>
      {shown ? (
        preview ? (
          <div className="flex justify-center overflow-auto border-t border-line p-2">
            <button type="button" title="Agrandir" className="max-w-full" onClick={() => setZoom(true)}>
              <img src={url} alt={kind} className="max-h-72 max-w-full object-contain" />
            </button>
          </div>
        ) : (
          <pre className={`overflow-auto border-t border-line px-3 py-2 font-mono text-[0.8125rem] leading-5 text-ink ${artifact ? 'max-h-96' : ''}`}>{text}</pre>
        )
      ) : null}
      {zoom && url !== null ? (
        <ImageLightbox onClose={() => setZoom(false)} {...(asSvg ? { onDownload: () => download(svgText, `${kind}.svg`, 'image/svg+xml;charset=utf-8') } : {})}>
          <img src={url} alt={kind} className="max-h-full max-w-full bg-card object-contain p-2" />
        </ImageLightbox>
      ) : null}
    </div>
  )
}
