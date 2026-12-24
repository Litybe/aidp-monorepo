import type { QuotaWindowView } from '../lib/useQuotaWindows'
import { QuotaBar, quotaTextClass } from './QuotaBar'

/** One quota window: name, percent used, bar and reset. */
export function QuotaMeter({ provider, label, percent, level, sub }: QuotaWindowView) {
  return (
    <div className="grid grid-cols-[1fr_auto] gap-x-2 gap-y-1 py-1.5">
      <span className="text-[12.5px] text-ink">{label}</span>
      <span className={`text-right font-mono text-xs tabular-nums ${quotaTextClass(level)}`}>
        {percent === null ? '—' : `${percent} % utilisé`}
        {level === 'danger' ? ' · attention' : ''}
      </span>
      <span className="col-span-2">
        <QuotaBar provider={provider} percent={percent} level={level} label={label} />
      </span>
      <span className="col-span-2 text-[11.5px] text-ink-faint">{sub}</span>
    </div>
  )
}
