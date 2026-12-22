import { Button } from '../../components/ui/Button'
import { useMemo, useState } from 'react'
import { runFileUrl } from '../../api/actions'
import { useFlow } from '../../api/f1queries'
import { CaptureGrid } from '../../components/CaptureGrid'
import { Icon } from '../../components/ui/Icon'
import { orderCaptures } from '../../lib/captures'
import { runIdsOf } from '../issue/flowTimeline'
import { useAllRunFiles } from '../issue/tabs'

/** « Captures » of the ticket's runs under the diff header; nothing when the ticket has none. */
export function DiffCaptures({ ticketKey }: { ticketKey: string }) {
  const flow = useFlow(ticketKey)
  const runIds = useMemo(() => runIdsOf(flow.data), [flow.data])
  const { files } = useAllRunFiles(runIds, runIds.length > 0)
  const items = useMemo(
    () => orderCaptures(files).map((file) => ({ key: `${file.runId}/${file.path}`, src: runFileUrl(file.runId, file.path), path: file.path, kind: file.kind })),
    [files],
  )
  const [open, setOpen] = useState(false)
  if (items.length === 0) return null
  return (
    <section aria-label="Captures" className="flex-none border-b border-line bg-panel px-4 py-2">
      <Button variant="bare" aria-expanded={open} className="inline-flex min-h-11 items-center gap-2 text-[13px] font-semibold text-ink" onClick={() => setOpen((value) => !value)}>
        <Icon name={open ? 'chevronDown' : 'chevronRight'} size={13} />
        Captures
        <span className="rounded-xs border border-line px-1 font-mono text-[11px] text-ink-faint tabular-nums">{items.length}</span>
      </Button>
      {open ? (
        <div className="max-h-[32vh] overflow-y-auto pb-2">
          <CaptureGrid items={items} />
        </div>
      ) : null}
    </section>
  )
}
