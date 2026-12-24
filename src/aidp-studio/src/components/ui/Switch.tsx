/** On/off toggle; the text beside it is the caller's. */
export function Switch({ checked, label, disabled, onChange }: { checked: boolean; label: string; disabled?: boolean; onChange: (next: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="group/switch grid h-9 w-11 shrink-0 place-items-center disabled:opacity-50 pointer-coarse:h-11"
    >
      <span aria-hidden="true" className={`relative block h-4 w-7 rounded-full transition-colors duration-180 ${checked ? 'bg-accent' : 'bg-line-strong'}`}>
        <span className={`absolute top-0.5 left-0.5 size-3 rounded-full bg-card transition-[scale,translate] duration-220 ease-[cubic-bezier(.3,1.35,.5,1)] group-active/switch:scale-x-130 ${checked ? 'origin-right translate-x-3' : 'origin-left'}`} />
      </span>
    </button>
  )
}
