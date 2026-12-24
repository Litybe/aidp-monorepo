import { useEffect, useRef, useState } from 'react'
import { Switch } from '../../components/ui/Switch'

const ULTRA = 'ultra'

/** The efforts as a slider, weakest on the left, and `ultra` as a switch of its own when the model has it. */
export function EffortPicker({ efforts, effort, defaultEffort, onChange }: { efforts: readonly string[]; effort: string; defaultEffort: string | null | undefined; onChange: (level: string) => void }) {
  const levels = efforts.filter((level) => level !== ULTRA)
  const ultra = effort === ULTRA
  const [beforeUltra, setBeforeUltra] = useState('')
  const [draft, setDraft] = useState<{ from: string; level: string } | null>(null)
  // A change relaunches a live session, so a level goes out once chosen, not at each step of the drag.
  const pending = useRef<string | null>(null)
  const fallback = [beforeUltra, defaultEffort].find((level) => level && levels.includes(level)) ?? levels.at(-1) ?? ''
  const shown = draft?.from === effort ? draft.level : ultra ? (levels.at(-1) ?? '') : levels.includes(effort) ? effort : fallback
  const commit = () => {
    const level = pending.current
    pending.current = null
    if (level !== null && level !== effort) onChange(level)
  }
  const lastCommit = useRef(commit)
  useEffect(() => {
    lastCommit.current = commit
  })
  useEffect(() => () => lastCommit.current(), [])
  return (
    <>
      <div className="flex items-center justify-between px-1 pb-1 text-[10px] text-ink-faint uppercase">
        Effort
        <span className="text-xs font-medium text-ink normal-case">{ultra ? ULTRA : shown}</span>
      </div>
      {levels.length > 0 ? (
        <div className={`px-1 ${ultra ? 'opacity-40' : ''}`}>
          <input
            type="range"
            aria-label="Effort"
            aria-valuetext={shown}
            className="block w-full accent-accent pointer-coarse:h-11"
            min={0}
            max={levels.length - 1}
            step={1}
            value={levels.indexOf(shown)}
            disabled={ultra}
            onChange={(event) => {
              const level = levels[Number(event.target.value)] ?? shown
              pending.current = level
              setDraft({ from: effort, level })
            }}
            onPointerUp={commit}
            onBlur={commit}
          />
          <div aria-hidden="true" className="flex justify-between text-[10px] text-ink-faint">
            <span>{levels[0]}</span>
            <span>{levels.at(-1)}</span>
          </div>
        </div>
      ) : null}
      {efforts.includes(ULTRA) ? (
        <div className="flex items-center justify-between pl-1 text-xs text-ink">
          Ultra
          <Switch
            label="Mode ultra"
            checked={ultra}
            disabled={ultra && levels.length === 0}
            onChange={(on) => {
              pending.current = null
              setBeforeUltra(shown)
              onChange(on ? ULTRA : fallback)
            }}
          />
        </div>
      ) : null}
    </>
  )
}
