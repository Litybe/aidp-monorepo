import { useEffect, useRef, useState } from 'react'
import { Button } from '../../components/ui/Button'
import { Switch } from '../../components/ui/Switch'

const ULTRA = 'ultra'

const SHORT_LABEL: Record<string, string> = {
  none: 'none',
  minimal: 'min',
  low: 'low',
  medium: 'med',
  high: 'high',
  xhigh: 'xh',
  max: 'max',
}

function labelPosition(index: number, count: number): { left: string; align: string } {
  if (count <= 1) return { left: '50%', align: '-translate-x-1/2' }
  if (index === 0) return { left: '0%', align: 'translate-x-0 pointer-coarse:pl-0!' }
  if (index === count - 1) return { left: '100%', align: '-translate-x-full pointer-coarse:pr-0!' }
  return { left: `calc(7px + (100% - 14px) * ${index / (count - 1)})`, align: '-translate-x-1/2' }
}

/** The efforts as a notched clickable slider, weakest on the left, and `ultra` as an unlocked switch when the model has it. */
export function EffortPicker({ efforts, effort, defaultEffort, onChange }: { efforts: readonly string[]; effort: string; defaultEffort: string | null | undefined; onChange: (level: string) => void }) {
  const levels = efforts.filter((level) => level !== ULTRA)
  const ultra = effort === ULTRA
  const [beforeUltra, setBeforeUltra] = useState('')
  // `sent`: a level went to the daemon and `effort` has not followed yet.
  const [draft, setDraft] = useState<{ from: string; level: string; sent: boolean } | null>(null)
  // A change relaunches a live session, so a drag commits once confirmed, not on every step.
  const pending = useRef<string | null>(null)
  const remembered =
    [beforeUltra, defaultEffort].find((level): level is string => Boolean(level && levels.includes(level))) ??
    levels.at(-1) ??
    ''
  const isDraft = draft?.from === effort
  const shown = isDraft ? draft.level : ultra ? remembered : levels.includes(effort) ? effort : remembered
  const ultraVisual = ultra && !isDraft
  const idx = Math.max(0, levels.indexOf(shown))
  const maxIdx = Math.max(1, levels.length - 1)
  const fillPercent = levels.length <= 1 ? 100 : (idx / maxIdx) * 100

  // The draft stays until `effort` follows, so the thumb does not jump back while the daemon answers.
  if (draft && draft.from !== effort) setDraft(null)

  const inFlight = draft?.sent ?? false
  const pickLevel = (level: string) => {
    pending.current = null
    setBeforeUltra(level)
    // Back to `effort` while another level is on its way still has to be sent.
    const sends = level !== effort || inFlight
    setDraft(sends ? { from: effort, level, sent: true } : null)
    if (sends) onChange(level)
  }
  const commit = () => {
    if (pending.current !== null) pickLevel(pending.current)
  }
  const lastCommit = useRef(commit)
  useEffect(() => {
    lastCommit.current = commit
  })
  useEffect(() => () => lastCommit.current(), [])

  return (
    <>
      <div className="flex items-center justify-between gap-2 px-1 pb-1 text-[10px] text-ink-faint uppercase">
        Effort
        <span className={`inline-flex items-center gap-1.5 text-xs font-medium normal-case ${ultraVisual ? 'text-accent' : 'text-ink'}`}>
          {ultraVisual ? (
            <>
              {ULTRA}
              {shown ? <span className="text-[10.5px] font-normal text-ink-faint">· base {shown}</span> : null}
            </>
          ) : (
            shown
          )}
        </span>
      </div>
      {levels.length > 0 ? (
        <div className="px-1">
          <div className="relative flex h-7 items-center pointer-coarse:h-11">
            <div aria-hidden="true" className="pointer-events-none absolute right-[7px] left-[7px] top-1/2 h-1 -translate-y-1/2">
              <div className="absolute inset-0 rounded-full bg-raised shadow-[inset_0_0_0_1px_var(--color-line)]" />
              <div
                className={`absolute top-0 bottom-0 left-0 rounded-full bg-accent transition-[width,opacity] duration-100 ${ultraVisual ? 'opacity-40' : ''}`}
                style={{ width: `${fillPercent}%` }}
              />
            </div>
            <div aria-hidden="true" className="pointer-events-none absolute right-[7px] left-[7px] top-1/2 h-0">
              {levels.map((level, index) => {
                const pos = levels.length <= 1 ? 50 : (index / maxIdx) * 100
                const isCurrent = index === idx
                const isPassed = index < idx
                const tone = isPassed ? (ultraVisual ? 'bg-accent/45' : 'bg-accent') : 'bg-line-strong'
                return (
                  <span
                    key={level}
                    className={`absolute top-0 size-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full shadow-[0_0_0_1.5px_var(--color-card)] transition-colors duration-100 ${tone} ${isCurrent ? 'opacity-0' : ''}`}
                    style={{ left: `${pos}%` }}
                  />
                )
              })}
            </div>
            <input
              type="range"
              aria-label="Effort"
              aria-valuetext={ultraVisual ? ULTRA : shown}
              data-ultra={ultraVisual ? 'true' : undefined}
              className="ep-range relative z-10 m-0 block h-7 w-full pointer-coarse:h-11"
              min={0}
              max={levels.length - 1}
              step={1}
              value={idx}
              onChange={(event) => {
                const level = levels[Number(event.target.value)] ?? shown
                pending.current = level
                setDraft({ from: effort, level, sent: inFlight })
              }}
              onPointerUp={() => {
                // A press on the notch already under the thumb sends no change, yet it leaves ultra.
                if (ultraVisual && pending.current === null) pending.current = shown
                commit()
              }}
              onBlur={commit}
            />
          </div>
          <div className="relative mt-0.5 h-5 pointer-coarse:h-11">
            {levels.map((level, index) => {
              const { left, align } = labelPosition(index, levels.length)
              const active = index === idx
              const textTone = active ? (ultraVisual ? 'font-medium text-ink-muted' : 'font-semibold text-ink') : 'text-ink-faint'
              return (
                <Button
                  key={level}
                  variant="bare"
                  aria-label={level}
                  aria-pressed={!ultraVisual && active}
                  title={level}
                  style={{ left }}
                  onMouseDown={() => {
                    pending.current = null
                  }}
                  onClick={() => pickLevel(level)}
                  className={`absolute top-0 rounded-xs px-0.5 py-0.5 text-[10px] leading-tight whitespace-nowrap transition-colors duration-120 hover:bg-raised hover:text-ink pointer-coarse:flex pointer-coarse:min-h-11 pointer-coarse:items-center ${align} ${textTone}`}
                >
                  {SHORT_LABEL[level] ?? level}
                </Button>
              )
            })}
          </div>
        </div>
      ) : null}
      {efforts.includes(ULTRA) ? (
        <div className="flex items-center justify-between pt-1 pl-1 text-xs text-ink">
          <span className="flex items-center gap-1.5">
            <span>Ultra</span>
            <span className="text-[10.5px] text-ink-faint">activable sur tout effort</span>
          </span>
          <Switch
            label="Mode ultra"
            checked={ultra}
            disabled={ultra && levels.length === 0}
            onChange={(on) => {
              pending.current = null
              setDraft({ from: effort, level: on ? shown : remembered, sent: true })
              if (on) {
                if (shown) setBeforeUltra(shown)
                onChange(ULTRA)
              } else {
                onChange(remembered)
              }
            }}
          />
        </div>
      ) : null}
    </>
  )
}
