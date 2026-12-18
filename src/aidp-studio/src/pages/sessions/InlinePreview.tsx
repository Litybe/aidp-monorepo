import { useContext, useEffect, useId, useMemo, useRef, useState } from 'react'
import { useSessionFileText } from '../../api/f1queries'
import { OpenLocalFileContext, SessionIdContext } from '../issue/markdown'

const HTML_FILE = /\.(html|htm)$/i
const MIN_H = 40
const MAX_H = 1200
export const CHAT_INSERT_EVENT = 'aidp:chat-insert'
const BTN = 'rounded-sm border border-line px-1.5 py-0.5 text-xs pointer-coarse:min-h-11'

/** The page of a `::preview`: theme variables, then `window.hermes.send` and a height report to the parent. */
export function buildPreviewSrcDoc(html: string, id: string, themeVars: Record<string, string>): string {
  const vars = Object.entries(themeVars).map(([k, v]) => `${k}: ${v};`).join(' ')
  const style = `<style>:root { ${vars} } html, body { margin: 0; background: transparent; color: var(--foreground); font-family: system-ui, sans-serif; }</style>`
  const wid = JSON.stringify(id).replace(/</g, '\\u003c')
  const script = `<script>window.hermes = { send(prompt) { parent.postMessage({ type: 'aidp:preview-send', id: ${wid}, prompt: String(prompt) }, '*'); } };
document.addEventListener('click', (e) => { const t = e.target instanceof Element ? e.target.closest('[data-hermes-send]') : null; if (t) window.hermes.send(t.getAttribute('data-hermes-send') || ''); });
new ResizeObserver(() => parent.postMessage({ type: 'aidp:preview-height', id: ${wid}, height: document.documentElement.scrollHeight }, '*')).observe(document.documentElement);</script>`
  return `${style}${script}${html}`
}

function currentThemeVars(): Record<string, string> {
  const css = getComputedStyle(document.documentElement)
  const names = ['--foreground', '--muted-foreground', '--accent', '--border', '--card', '--background']
  return Object.fromEntries(names.map((n) => [n, css.getPropertyValue(n).trim()]).filter(([, v]) => v))
}

/** `::preview{file="x.html"}`: the HTML file of the session in a script-only sandbox (no same-origin). */
export function InlinePreview({ file }: { file: string }) {
  const sessionId = useContext(SessionIdContext)
  const open = useContext(OpenLocalFileContext)
  const text = useSessionFileText(sessionId ?? '', file, Boolean(sessionId) && HTML_FILE.test(file))
  const widgetId = useId()
  const ref = useRef<HTMLIFrameElement>(null)
  const [height, setHeight] = useState(200)
  const [view, setView] = useState<'preview' | 'source'>('preview')
  const name = file.split(/[\\/]/).pop() ?? file
  const srcDoc = useMemo(() => (text.data === undefined ? '' : buildPreviewSrcDoc(text.data, widgetId, currentThemeVars())), [text.data, widgetId])
  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const data = event.data as { id?: string; type?: string; height?: number; prompt?: string } | null
      if (event.source !== ref.current?.contentWindow || data?.id !== widgetId) return
      if (data.type === 'aidp:preview-height' && typeof data.height === 'number') setHeight(Math.min(MAX_H, Math.max(MIN_H, data.height)))
      else if (data.type === 'aidp:preview-send' && typeof data.prompt === 'string') window.dispatchEvent(new CustomEvent(CHAT_INSERT_EVENT, { detail: { text: data.prompt, fenced: false } }))
    }
    window.addEventListener('message', onMessage)
    return () => window.removeEventListener('message', onMessage)
  }, [widgetId])
  const openBtn = open ? <button type="button" className={`${BTN} text-ink-muted hover:text-ink`} onClick={() => open(file)}>{sessionId && HTML_FILE.test(file) ? 'Panneau' : 'Ouvrir'}</button> : null
  if (!sessionId || !HTML_FILE.test(file)) {
    return <div className="my-2 flex items-center gap-2 rounded-card border border-line bg-card p-2 text-sm"><span className="min-w-0 flex-1 truncate font-mono text-xs">{name}</span>{openBtn}</div>
  }
  return (
    <div className="my-2 overflow-hidden rounded-card border border-line bg-card">
      <div className="flex items-center gap-1 border-b border-line px-2 py-1">
        <span className="min-w-0 flex-1 truncate font-mono text-xs text-ink-muted" title={file}>{name}</span>
        {(['preview', 'source'] as const).map((id) => (
          <button key={id} type="button" aria-pressed={view === id} className={`${BTN} ${view === id ? 'text-accent' : 'text-ink-muted hover:text-ink'}`} onClick={() => setView(id)}>{id === 'preview' ? 'Aperçu' : 'Source'}</button>
        ))}
        {openBtn}
      </div>
      {text.isPending ? <p className="p-3 text-xs text-ink-faint">Chargement…</p> : text.isError ? <p role="alert" className="p-3 text-xs text-ink-muted">Fichier introuvable.</p> : view === 'preview' ? (
        <iframe ref={ref} sandbox="allow-scripts" srcDoc={srcDoc} style={{ height }} className="w-full border-0" title={name} />
      ) : (
        <pre className="m-0 max-h-96 overflow-auto p-3 font-mono text-xs whitespace-pre-wrap text-ink-soft">{text.data}</pre>
      )}
    </div>
  )
}
