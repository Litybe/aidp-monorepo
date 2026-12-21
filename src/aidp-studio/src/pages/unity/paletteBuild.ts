export interface ParsedPalette {
  colors: string[]
  invalid: string[]
}

/** `#fff, 112233` -> `#ffffff`, `#112233`: lowercase `#rrggbb`, deduplicated, bad tokens apart. */
export function parsePaletteInput(text: string): ParsedPalette {
  const colors: string[] = []
  const invalid: string[] = []
  for (const token of text.split(/[\s,;]+/).filter(Boolean)) {
    const digits = token.replace(/^#/, '').toLowerCase()
    if (!/^([0-9a-f]{3}|[0-9a-f]{6})$/.test(digits)) {
      invalid.push(token)
      continue
    }
    const full = digits.length === 3 ? [...digits].map((c) => c + c).join('') : digits
    if (!colors.includes(`#${full}`)) colors.push(`#${full}`)
  }
  return { colors, invalid }
}

export interface Sparkline {
  points: { x: number; y: number }[]
  path: string
  yOf: (value: number) => number
}

/** Maps `values` into a `width` x `height` box, y axis from 0 to `max(values, ceiling)`, `pad` px margin. */
export function sparkline(values: number[], width: number, height: number, ceiling = 0, pad = 4): Sparkline {
  const top = Math.max(ceiling, ...values, 1e-9)
  const yOf = (value: number) => height - pad - (Math.max(0, value) / top) * (height - 2 * pad)
  const step = values.length > 1 ? (width - 2 * pad) / (values.length - 1) : 0
  const points = values.map((value, i) => ({ x: values.length > 1 ? pad + i * step : width / 2, y: yOf(value) }))
  const path = points.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ')
  return { points, path, yOf }
}

export const FRAME_BUDGET_MS = 1000 / 60

/** `ok` within the 60 FPS budget, `warn` up to 30 FPS, `err` beyond. */
export function frameTone(ms: number): 'ok' | 'warn' | 'err' {
  if (ms <= FRAME_BUDGET_MS + 0.05) return 'ok'
  return ms <= 1000 / 30 ? 'warn' : 'err'
}
