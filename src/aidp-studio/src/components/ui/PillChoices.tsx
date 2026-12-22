export interface PillChoice {
  id: string
  label: string
  /** Why the choice cannot be picked. */
  blocked?: string | null
}

/** A row of exclusive pills (effort level, provider). */
export function PillChoices({ choices, value, onChange }: { choices: readonly PillChoice[]; value: string; onChange: (id: string) => void }) {
  return (
    <div className="flex flex-wrap gap-1">
      {choices.map(({ id, label, blocked }) => (
        <button
          key={id}
          type="button"
          aria-pressed={id === value}
          disabled={Boolean(blocked)}
          title={blocked ?? undefined}
          onClick={() => onChange(id)}
          className={`rounded-full px-2.5 py-1 text-xs disabled:opacity-40 ${id === value ? 'bg-accent text-on-accent' : 'bg-surface/60 text-ink-muted hover:bg-accent/15'}`}
        >
          {label}
        </button>
      ))}
    </div>
  )
}
