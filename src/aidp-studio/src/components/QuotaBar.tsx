import { quotaFill, type QuotaLevel } from '../lib/quotas'

const TEXT_COLOR: Record<QuotaLevel, string> = {
  ok: 'text-ink',
  warn: 'text-accent',
  danger: 'text-err',
  unknown: 'text-ink-faint',
}

/** Text colour of a quota figure, shared by every place that prints one next to a {@link QuotaBar}. */
export const quotaTextClass = (level: QuotaLevel): string => TEXT_COLOR[level]

/** The progress bar of a quota: provider colour, turning amber then red as the quota runs low. `compact` is the inline bottom-bar version. */
export function QuotaBar({ provider, percent, level, label, compact = false }: { provider: string; percent: number | null; level: QuotaLevel; label: string; compact?: boolean }) {
  const value = Math.min(100, Math.max(0, percent ?? 0))
  const fill = quotaFill(provider, level)
  return (
    <span
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value}
      className={`relative block overflow-hidden rounded-full bg-raised ring-1 ring-line/60 ${compact ? 'inline-block h-1.5 w-9 align-middle' : 'h-2 w-full'}`}
    >
      <span
        className={`block h-full rounded-full transition-[width] duration-500 ${level === 'danger' ? 'animate-pulse' : ''}`}
        style={{ width: `${value}%`, background: `linear-gradient(90deg, ${fill}, color-mix(in srgb, ${fill} 75%, white))` }}
      />
    </span>
  )
}
