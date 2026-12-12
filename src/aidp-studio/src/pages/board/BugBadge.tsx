/** Red « BUG » tag of a bug ticket: bugs run in their own lane and are tested first. */
export function BugBadge() {
  return (
    <span
      className="inline-flex h-5 shrink-0 items-center rounded-xs border border-err/50 bg-err/10 px-1.5 font-mono text-[10px] font-semibold tracking-wide text-err"
      title="Bug : lane dédiée, testé en priorité"
      aria-label="Bug"
    >
      BUG
    </span>
  )
}
