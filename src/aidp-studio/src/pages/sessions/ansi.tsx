import type { ReactNode } from 'react'

// eslint-disable-next-line no-control-regex
const SGR = /\x1b\[([0-9;]*)m/g
// OSC (to BEL or ST), then the other CSI sequences.
// eslint-disable-next-line no-control-regex
const OTHER = /\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b\[(?![0-9;]*m)[0-?]*[ -/]*[@-~]/g
// eslint-disable-next-line no-control-regex
const ANY = /\x1b[[\]]/

const COLORS = ['text-ink-faint', 'text-err', 'text-ok', 'text-accent', 'text-st-running', 'text-st-human', 'text-st-pending', 'text-ink']

/** True when the text carries escape sequences. */
export const hasAnsi = (text: string): boolean => ANY.test(text)

interface Style {
  bold: boolean
  dim: boolean
  italic: boolean
  underline: boolean
  fg: string | null
}

const PLAIN: Style = { bold: false, dim: false, italic: false, underline: false, fg: null }

function apply(style: Style, codes: string): Style {
  let next = { ...style }
  for (const part of codes === '' ? ['0'] : codes.split(';')) {
    const code = Number(part)
    if (code === 0) next = { ...PLAIN }
    else if (code === 1) next.bold = true
    else if (code === 2) next.dim = true
    else if (code === 3) next.italic = true
    else if (code === 4) next.underline = true
    else if (code === 22) next.bold = next.dim = false
    else if (code === 39) next.fg = null
    else if (code >= 30 && code <= 37) next.fg = COLORS[code - 30] ?? null
    else if (code >= 90 && code <= 97) next.fg = COLORS[code - 90] ?? null
  }
  return next
}

const classOf = (s: Style): string => [s.fg, s.bold && 'font-bold', s.dim && 'opacity-60', s.italic && 'italic', s.underline && 'underline'].filter(Boolean).join(' ')

/** Text with its SGR colours and styles as spans; any other escape sequence is dropped. */
export function AnsiText({ text }: { text: string }): ReactNode {
  const clean = text.replace(OTHER, '')
  const out: ReactNode[] = []
  let style = PLAIN
  let last = 0
  const push = (to: number) => {
    const chunk = clean.slice(last, to)
    if (!chunk) return
    const cls = classOf(style)
    out.push(cls ? <span key={out.length} className={cls}>{chunk}</span> : chunk)
  }
  for (const match of clean.matchAll(SGR)) {
    push(match.index)
    style = apply(style, match[1] ?? '')
    last = match.index + match[0].length
  }
  push(clean.length)
  return <>{out}</>
}
