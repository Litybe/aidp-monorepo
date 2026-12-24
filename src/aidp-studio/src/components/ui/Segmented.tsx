import { useId } from 'react'
import { Marker } from './Marker'

/** A compact row of exclusive choices. */
export function Segmented<T extends string>({ label, choices, value, onChange, className = '' }: { label: string; choices: readonly (readonly [T, string])[]; value: T; onChange: (value: T) => void; className?: string }) {
  const group = useId()
  return (
    <div role="group" aria-label={label} className={`inline-flex rounded-sm border border-line p-px text-[11px] font-medium ${className}`}>
      {choices.map(([id, text]) => (
        <button
          key={id}
          type="button"
          aria-pressed={value === id}
          onClick={() => onChange(id)}
          className={`relative isolate flex-1 rounded-xs px-1.5 py-0.5 pointer-coarse:min-h-11 ${value === id ? 'text-ink' : 'text-ink-faint hover:text-ink'}`}
        >
          {value === id ? <Marker group={group} className="absolute inset-0 -z-10 rounded-xs bg-raised" /> : null}
          {text}
        </button>
      ))}
    </div>
  )
}
