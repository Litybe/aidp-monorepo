/** « bloqué par N » tag: the dispatcher holds the ticket back while N blockers are open. */
export function BlockedByBadge({ count }: { count: number }) {
  return (
    <span
      className="inline-flex h-5 shrink-0 items-center rounded-xs border border-accent/50 bg-accent/10 px-1.5 font-mono text-[10px] font-semibold text-accent"
      title="Le dispatch attend que ces tickets soient terminés"
      aria-label={`Bloqué par ${count}`}
    >
      bloqué par {count}
    </span>
  )
}
