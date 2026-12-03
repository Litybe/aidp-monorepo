import { useState } from 'react'
import { BUTTON, INPUT, SELECT } from '../../components/ui/classes'
import { addToChain, moveItem, removeAt, toggleValue } from './providersDraft'

/** Touch target on a phone, compact from `md`. */
export const TOUCH = 'min-h-11 md:min-h-0'
export const FIELD = `${INPUT} ${TOUCH} w-full min-w-0`
export const SELECT_FIELD = `${SELECT} ${TOUCH} w-full min-w-0`
export const BTN = `${BUTTON} ${TOUCH}`

export function Errors({ messages }: { messages: string[] }) {
  return messages.length === 0 ? null : (
    <span role="alert" className="block text-xs text-rose-400">
      {messages.join(' ; ')}
    </span>
  )
}

interface ChainProps {
  label: string
  chain: string[]
  /** Provider ids that can still be added. */
  candidates: string[]
  onChange: (chain: string[]) => void
}

/** An ordered list of provider ids, edited with ↑ ↓ × and an « ajouter » select (works without drag and drop). */
export function ChainEditor({ label, chain, candidates, onChange }: ChainProps) {
  const remaining = candidates.filter((id) => !chain.includes(id))
  return (
    <div className="flex flex-col gap-1.5" role="group" aria-label={label}>
      {chain.length === 0 ? <p className="text-xs text-ink-faint">Chaîne vide.</p> : null}
      <ol className="flex flex-col gap-1">
        {chain.map((id, index) => (
          <li key={id} className="flex items-center gap-1 rounded-md border border-line bg-raised px-2 py-1">
            <span className="w-5 shrink-0 text-xs text-ink-faint">{index + 1}.</span>
            <span className="min-w-0 flex-1 break-all text-sm text-ink">{id}</span>
            <button type="button" className={`${BTN} px-3`} aria-label={`Monter ${id} (${label})`} disabled={index === 0} onClick={() => onChange(moveItem(chain, index, -1))}>
              ↑
            </button>
            <button type="button" className={`${BTN} px-3`} aria-label={`Descendre ${id} (${label})`} disabled={index === chain.length - 1} onClick={() => onChange(moveItem(chain, index, 1))}>
              ↓
            </button>
            <button type="button" className={`${BTN} px-3`} aria-label={`Retirer ${id} (${label})`} onClick={() => onChange(removeAt(chain, index))}>
              ×
            </button>
          </li>
        ))}
      </ol>
      {remaining.length > 0 ? (
        <select className={SELECT_FIELD} aria-label={`Ajouter à ${label}`} value="" onChange={(event) => onChange(addToChain(chain, event.target.value))}>
          <option value="">Ajouter un fournisseur…</option>
          {remaining.map((id) => (
            <option key={id} value={id}>
              {id}
            </option>
          ))}
        </select>
      ) : null}
    </div>
  )
}

interface ChipProps {
  label: string
  options: readonly string[]
  value: string[]
  onChange: (value: string[]) => void
  /** Offers a text input for values outside `options`. */
  free?: boolean
  labelOf?: (item: string) => string
}

/** Multi-select as toggle chips (`aria-pressed`), plus free values when `free`. */
export function ChipSelect({ label, options, value, onChange, free = false, labelOf = (item) => item }: ChipProps) {
  const [text, setText] = useState('')
  const all = [...options, ...value.filter((item) => !options.includes(item))]
  const add = () => {
    const item = text.trim()
    if (item !== '' && !value.includes(item)) onChange([...value, item])
    setText('')
  }
  return (
    <div className="flex flex-col gap-1.5" role="group" aria-label={label}>
      <div className="flex flex-wrap gap-1.5">
        {all.map((item) => {
          const on = value.includes(item)
          return (
            <button
              key={item}
              type="button"
              aria-pressed={on}
              onClick={() => onChange(toggleValue(value, item))}
              className={`min-h-11 max-w-full break-all rounded-full border px-3 text-xs md:min-h-8 ${on ? 'border-accent-strong/40 bg-accent-soft text-accent' : 'border-line-strong text-ink-muted hover:bg-raised'}`}
            >
              {labelOf(item)}
            </button>
          )
        })}
      </div>
      {free ? (
        <div className="flex gap-1.5">
          <input
            className={FIELD}
            aria-label={`Autre valeur (${label})`}
            placeholder="autre…"
            value={text}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter') {
                event.preventDefault()
                add()
              }
            }}
          />
          <button type="button" className={BTN} disabled={text.trim() === ''} onClick={add} aria-label={`Ajouter une valeur (${label})`}>
            Ajouter
          </button>
        </div>
      ) : null}
    </div>
  )
}
