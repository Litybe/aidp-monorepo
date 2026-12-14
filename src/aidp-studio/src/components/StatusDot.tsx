export type DotTone = 'ok' | 'warn' | 'danger' | 'muted'

const TONE: Record<DotTone, string> = {
  ok: 'bg-ok ring-ok/25',
  warn: 'bg-accent ring-accent/25',
  danger: 'bg-err ring-err/25',
  muted: 'bg-ink-faint ring-ink-faint/20',
}

/** A static dot with a soft halo: no pulse, no glow, no animation. */
export function StatusDot({ tone }: { tone: DotTone }) {
  return <span aria-hidden="true" className={`inline-block size-2 shrink-0 rounded-full ring-3 ${TONE[tone]}`} />
}
