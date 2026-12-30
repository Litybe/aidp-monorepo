import type { CiTestsReport } from '../../../api/generated/CiTestsReport'
import { Pill } from '../../../components/ui/Pill'
import { ciCounts } from './ciModel'

/** « CI 812/1760 · 1 KO » in the issue header. */
export function CiBadge({ report, atCiStep }: { report: CiTestsReport | null | undefined; atCiStep: boolean }) {
  if (!report) return atCiStep ? <Pill>CI en attente</Pill> : null
  const { done, total, failed } = ciCounts(report.platforms)
  return (
    <Pill className="tabular-nums">
      {`CI ${done}/${total} · `}
      <span className={failed ? 'text-err' : 'text-ok'}>{`${failed} KO`}</span>
    </Pill>
  )
}
