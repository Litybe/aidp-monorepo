import { CARD } from '../../components/ui/classes'

/** One figure of a report: label, value, optional detail. */
export function Kpi({ label, value, detail, tone = '' }: { label: string; value: string | number; detail?: string | undefined; tone?: string }) {
  return (
    <div className={CARD}>
      <p className="text-xs text-ink-muted">{label}</p>
      <p className={`text-xl font-semibold ${tone}`}>{value}</p>
      {detail ? <p className="text-[11px] text-ink-muted">{detail}</p> : null}
    </div>
  )
}
