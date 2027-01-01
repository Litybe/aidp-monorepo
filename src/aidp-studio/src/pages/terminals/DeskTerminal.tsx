import { Button } from '../../components/ui/Button'
import { useCallback, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from 'react'
import { copyText } from '../../lib/clipboard'
import { getFrame, gridSize, keyAction, runStyle, setActive, subscribeFrame, term } from './deskTerm'

const FONT = '12.5px var(--font-mono)'
// Box and block glyphs (U+2500-U+259F) fill the whole line only when the line height is the font's cell height.
const LINE_HEIGHT = 17

/** Draws the grid the Desk shell pushes for terminal `id`; keys, paste, wheel and selection go back to Rust. */
export function DeskTerminal({ id, active = true, onSendToChat }: { id: number; active?: boolean; onSendToChat?: (text: string) => void }) {
  const frame = useSyncExternalStore(subscribeFrame(id), () => getFrame(id))
  const box = useRef<HTMLDivElement>(null)
  const probe = useRef<HTMLSpanElement>(null)
  const [cellW, setCellW] = useState(8)
  const [focused, setFocused] = useState(false)
  const size = useRef('')
  const wheel = useRef(0)
  const anchor = useRef<{ row: number; col: number; right: boolean; kind: string } | null>(null)
  const last = useRef('')

  const send = useCallback((cmd: string, args: Record<string, unknown> = {}) => void term(cmd, { id, ...args }).catch(() => undefined), [id])

  // Cell size from a probe, grid size from the box: one `term_resize` per change.
  useLayoutEffect(() => {
    const el = box.current
    const p = probe.current
    if (!el || !p) return
    const fit = () => {
      const w = p.getBoundingClientRect().width / 10
      setCellW(w)
      const { cols, rows } = gridSize(el.clientWidth, el.clientHeight, w, LINE_HEIGHT)
      const key = `${cols}x${rows}`
      if (key !== size.current) {
        size.current = key
        send('term_resize', { cols, rows })
      }
    }
    fit()
    const observer = new ResizeObserver(fit)
    observer.observe(el)
    return () => observer.disconnect()
  }, [send])

  useEffect(() => {
    if (active) box.current?.focus({ preventScroll: true })
  }, [active])

  const paste = (text: string) => {
    if (text) send('term_paste', { text })
  }
  const copy = () =>
    term<string | null>('term_copy', { id }).then((text) => {
      if (text) void copyText(text)
      return text
    })

  const cell = (e: React.MouseEvent) => {
    const r = box.current!.getBoundingClientRect()
    const x = Math.max(0, e.clientX - r.left)
    return { row: Math.max(0, Math.floor((e.clientY - r.top) / LINE_HEIGHT)), col: Math.floor(x / cellW), right: x % cellW > cellW / 2 }
  }

  return (
    <div
      ref={box}
      tabIndex={0}
      role="textbox"
      aria-label="Terminal"
      aria-multiline
      className={`relative h-full min-h-0 w-full cursor-text select-none overflow-hidden rounded-sm bg-term text-[#efe6d4] outline-none ${focused ? 'ring-1 ring-accent' : ''}`}
      style={{ font: FONT, lineHeight: `${LINE_HEIGHT}px` }}
      onFocus={() => {
        setFocused(true)
        setActive(id)
      }}
      onBlur={() => setFocused(false)}
      onKeyDown={(e) => {
        const action = keyAction({ ...e, altGraph: e.getModifierState('AltGraph') })
        if (!action) return
        if (action.kind === 'paste') return // the browser's `paste` event follows
        // Ctrl+C copies a selection; without one it is ^C.
        if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'c' && frame?.selected) {
          e.preventDefault()
          void copy().then(() => send('term_select', { phase: 'clear', row: 0, col: 0, right: false }))
          return
        }
        e.preventDefault()
        if (action.kind === 'copy') void copy()
        else if (action.kind === 'text') send('term_input', { data: action.data })
        else send('term_input', { key: action.key })
      }}
      onPaste={(e) => {
        e.preventDefault()
        paste(e.clipboardData.getData('text'))
      }}
      onContextMenu={(e) => {
        e.preventDefault()
        void copy().then((text) => {
          if (text) return send('term_select', { phase: 'clear', row: 0, col: 0, right: false })
          return navigator.clipboard.readText().then(paste)
        }).catch(() => undefined)
      }}
      onWheel={(e) => {
        wheel.current += (e.deltaMode === 1 ? e.deltaY * LINE_HEIGHT : e.deltaY) / LINE_HEIGHT
        const n = Math.trunc(wheel.current)
        if (n !== 0) {
          wheel.current -= n
          send('term_scroll', { delta: -n })
        }
      }}
      onPointerDown={(e) => {
        if (e.button !== 0) return
        box.current?.focus({ preventScroll: true })
        box.current?.setPointerCapture(e.pointerId)
        const c = cell(e)
        const kind = e.detail >= 3 ? 'lines' : e.detail === 2 ? 'semantic' : 'simple'
        anchor.current = { ...c, kind }
        last.current = ''
        if (kind === 'simple') send('term_select', { phase: 'clear', ...c })
        else send('term_select', { phase: 'start', kind, ...c })
      }}
      onPointerMove={(e) => {
        const a = anchor.current
        if (!a) return
        const c = cell(e)
        const key = `${c.row},${c.col},${c.right}`
        if (key === last.current) return
        if (last.current === '' && a.kind === 'simple') {
          if (c.row === a.row && c.col === a.col && c.right === a.right) return
          send('term_select', { phase: 'start', kind: 'simple', row: a.row, col: a.col, right: a.right })
        }
        last.current = key
        send('term_select', { phase: 'update', ...c })
      }}
      onPointerUp={(e) => {
        anchor.current = null
        box.current?.releasePointerCapture(e.pointerId)
      }}
    >
      <span ref={probe} aria-hidden className="invisible absolute whitespace-pre">
        MMMMMMMMMM
      </span>
      {frame?.lines.map((runs, row) => (
        <div key={row} className="whitespace-pre" style={{ height: LINE_HEIGHT }}>
          {runs.map((run, i) => (
            <span key={i} style={runStyle(run)}>
              {run.t}
            </span>
          ))}
        </div>
      ))}
      {frame?.cursor ? (
        <span
          aria-hidden
          className="pointer-events-none absolute bg-[#e4e4e4]/60"
          style={{
            left: frame.cursor.col * cellW,
            top: frame.cursor.row * LINE_HEIGHT,
            width: frame.cursor.shape === 'beam' ? 2 : cellW,
            height: frame.cursor.shape === 'underline' ? 2 : LINE_HEIGHT,
            marginTop: frame.cursor.shape === 'underline' ? LINE_HEIGHT - 2 : 0,
            ...(focused ? {} : { background: 'transparent', outline: '1px solid #e4e4e4' }),
          }}
        />
      ) : null}
      {onSendToChat ? (
        <Button
          variant="bare"
          className="absolute right-2 top-1 rounded-sm border border-white/20 bg-black/60 px-1.5 text-xs text-[#c4c4c8] hover:text-white"
          onPointerDown={(e) => e.stopPropagation()}
          onKeyDown={(e) => e.stopPropagation()}
          onClick={() => void term<string | null>('term_copy', { id }).then((text) => text && onSendToChat(text)).catch(() => undefined)}
        >
          Ajouter au chat
        </Button>
      ) : null}
      {frame?.lost ? (
        <span role="alert" className="pointer-events-none absolute bottom-1 right-2 rounded-sm bg-black/80 px-1.5 text-xs text-[#f87171]">
          Saisie non transmise : {frame.lost}
        </span>
      ) : null}
      {frame?.dead ? (
        <span className={`pointer-events-none absolute right-2 ${onSendToChat ? 'top-7' : 'top-1'} rounded bg-black/60 px-1.5 text-xs text-[#c4c4c8]`}>
          terminé{frame.exit !== null ? ` (${frame.exit})` : ''}
        </span>
      ) : null}
    </div>
  )
}
