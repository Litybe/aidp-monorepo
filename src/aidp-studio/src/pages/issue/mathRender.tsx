import { useEffect, useRef, useState } from 'react'

/** Above this size a diagram or formula stays raw text: no Mermaid, no KaTeX. */
export const RENDER_MAX_CHARS = 50_000

type Katex = typeof import('katex').default
let katexPromise: Promise<Katex> | null = null

/** KaTeX and its stylesheet/fonts (bundled locally, offline) are fetched once, on the first formula. */
function loadKatex(): Promise<Katex> {
  katexPromise ??= Promise.all([import('katex'), import('katex/dist/katex.min.css')]).then(([module]) => module.default)
  return katexPromise
}

/** A TeX formula drawn by KaTeX into a DOM node (never as HTML). Raw source while streaming, loading, too long or invalid. */
export function MathView({ expr, display, streaming = false }: { expr: string; display: boolean; streaming?: boolean }) {
  const node = useRef<HTMLSpanElement>(null)
  const [katex, setKatex] = useState<Katex | null>(null)
  const [failed, setFailed] = useState(false)
  const raw = streaming || failed || expr.length > RENDER_MAX_CHARS
  useEffect(() => {
    if (raw) return
    let live = true
    loadKatex().then(setKatex, () => live && setFailed(true))
    return () => {
      live = false
    }
  }, [raw])
  const ready = !raw && katex !== null
  useEffect(() => {
    if (!ready || !node.current) return
    katex.render(expr, node.current, { displayMode: display, throwOnError: false, strict: 'ignore', trust: false, maxExpand: 1000, maxSize: 100 })
  }, [ready, katex, expr, display])
  if (!ready) return display ? <pre className="overflow-x-auto font-mono text-[0.8125rem] whitespace-pre-wrap text-ink-soft">{expr}</pre> : <code className="rounded-xs bg-raised px-1 font-mono text-[0.8125rem]">{expr}</code>
  return <span ref={node} className={display ? 'block' : undefined} aria-label={expr} />
}
