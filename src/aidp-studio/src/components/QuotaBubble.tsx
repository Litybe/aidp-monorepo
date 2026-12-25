import { memo } from 'react'
import { quotaFill } from '../lib/quotas'
import { tightestWindow, useQuotaWindows } from '../lib/useQuotaWindows'
import { quotaTextClass } from './QuotaBar'
import { QuotaMeter } from './QuotaMeter'
import { RefreshQuotasButton } from './RefreshQuotasButton'
import { Popover } from './ui/Popover'

/** Phone session header: the most used quota as a ring and its percent; a tap lists every window. */
export const QuotaBubble = memo(function QuotaBubble() {
  const windows = useQuotaWindows()
  const top = tightestWindow(windows)
  const label = top ? `Quotas : ${top.label}, ${top.percent} % utilisé` : 'Quotas : aucun relevé'
  const ring = top ? `conic-gradient(${quotaFill(top.provider, top.level)} ${top.percent}%, var(--color-line) 0)` : 'var(--color-line)'
  return (
    <Popover
      label={label}
      panelLabel="Quotas"
      headerAction={<RefreshQuotasButton mode="label" />}
      title={label}
      sheet
      align="right"
      className="flex size-10 shrink-0 items-center justify-center rounded-full"
      trigger={
        <span className="flex size-full items-center justify-center rounded-full p-[3px]" style={{ background: ring }}>
          <span className={`flex size-full items-center justify-center rounded-full bg-raised text-xs font-semibold tabular-nums ${quotaTextClass(top?.level ?? 'unknown')}`}>{top ? top.percent : '—'}</span>
        </span>
      }
    >
      {() => windows.map((window) => <QuotaMeter key={window.label} {...window} />)}
    </Popover>
  )
})
