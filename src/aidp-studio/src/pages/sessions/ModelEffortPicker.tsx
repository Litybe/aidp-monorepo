import { useEffect, useRef, useState } from 'react'
import type { ModelChoice } from '../../api/generated/ModelChoice'
import { groupByProvider } from '../issue/stream'

type Props = {
  choices: readonly ModelChoice[]
  /** Id of the active model, or null when it is not in `choices`. */
  modelId: string | null
  /** Label shown when `modelId` is not in `choices`. */
  fallbackLabel?: string | null
  efforts: readonly string[]
  effort: string
  disabled?: boolean
  onChangeModel: (id: string) => void
  onChangeEffort: (level: string) => void
}

const labelOf = (choice: ModelChoice) => choice.label || choice.id

/** Pill trigger + popover card (model list, effort pills) replacing the composer's two native selects. */
export function ModelEffortPicker({ choices, modelId, fallbackLabel, efforts, effort, disabled, onChangeModel, onChangeEffort }: Props) {
  const [open, setOpen] = useState(false)
  const root = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    const onDown = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false)
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setOpen(false)
    }
    document.addEventListener('mousedown', onDown)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('mousedown', onDown)
      document.removeEventListener('keydown', onKey)
    }
  }, [open])

  const current = choices.find((choice) => choice.id === modelId)
  const name = current ? labelOf(current) : (fallbackLabel ?? 'Modèle')
  const groups = groupByProvider(choices) ?? [{ provider: '', choices: [...choices] }]
  return (
    <div ref={root} className="relative">
      <button
        type="button"
        aria-label="Changer de modèle et d'effort"
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={disabled}
        onClick={() => setOpen((value) => !value)}
        className="flex h-7 max-w-56 items-center gap-1.5 rounded-full border border-line bg-canvas px-2.5 text-xs text-ink-muted hover:bg-accent/10 hover:text-ink aria-expanded:bg-accent/15 aria-expanded:text-ink disabled:opacity-50 disabled:hover:bg-canvas pointer-coarse:h-11"
      >
        <span className="truncate">{name}</span>
        {effort ? (
          <>
            <span aria-hidden className="text-ink-faint">·</span>
            <span className="shrink-0">{effort}</span>
          </>
        ) : null}
        <svg aria-hidden viewBox="0 0 12 12" className={`size-3 shrink-0 transition-transform ${open ? 'rotate-180' : ''}`} fill="none" stroke="currentColor" strokeWidth="1.5">
          <path d="M3 4.5 6 7.5 9 4.5" />
        </svg>
      </button>
      {open ? (
        <div role="dialog" aria-label="Modèle et effort" className="absolute bottom-full left-0 z-40 mb-2 w-72 rounded-card border border-line-strong bg-card p-2 shadow-[var(--shadow-popover)]">
          <div className="px-1 pb-1 text-[10px] uppercase text-ink-faint">Modèle</div>
          <div className="max-h-60 overflow-y-auto">
            {groups.map((group) => (
              <div key={group.provider}>
                {group.provider ? <div className="px-2 pt-1 text-[10px] uppercase text-ink-faint">{group.provider}</div> : null}
                {group.choices.map((choice) => {
                  const active = choice.id === modelId
                  return (
                    <button
                      key={choice.id}
                      type="button"
                      aria-pressed={active}
                      onClick={() => {
                        onChangeModel(choice.id)
                        setOpen(false)
                      }}
                      className={`flex w-full items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left text-xs hover:bg-accent/10 ${active ? 'bg-accent/15 font-medium text-ink' : 'text-ink-muted'}`}
                    >
                      <span className="truncate">{labelOf(choice)}</span>
                      {active ? <span aria-hidden>✓</span> : null}
                    </button>
                  )
                })}
              </div>
            ))}
          </div>
          {efforts.length > 0 ? (
            <>
              <div className="my-2 border-t border-line" />
              <div className="px-1 pb-1 text-[10px] uppercase text-ink-faint">Effort</div>
              <div className="flex flex-wrap gap-1">
                {efforts.map((level) => (
                  <button
                    key={level}
                    type="button"
                    aria-pressed={level === effort}
                    onClick={() => onChangeEffort(level)}
                    className={`rounded-full px-2.5 py-1 text-xs ${level === effort ? 'bg-accent text-white' : 'bg-surface/60 text-ink-muted hover:bg-accent/15'}`}
                  >
                    {level}
                  </button>
                ))}
              </div>
            </>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}
