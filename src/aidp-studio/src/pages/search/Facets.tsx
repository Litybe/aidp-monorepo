import { Button } from '../../components/ui/Button'
import { Icon } from '../../components/ui/Icon'

export const CHIP = 'inline-flex h-[26px] items-center gap-1.5 rounded-sm border border-line bg-card px-2.5 text-xs text-ink-muted hover:border-line-strong hover:text-ink'
export const CHIP_ACTIVE = 'inline-flex h-[26px] items-center gap-1.5 rounded-sm border border-accent bg-accent-soft px-2.5 text-xs text-ink'

export interface FacetOption {
  key: string
  label: string
  count?: number
  on: boolean
  onToggle: () => void
}

/** One filter of the search: the phone shows it as chips, the side column as a list. */
export interface Facet {
  title: string
  options: readonly FacetOption[]
  /** Said when there is no option. */
  empty?: string
  capitalize?: boolean
}

export function FacetChips({ facet }: { facet: Facet }) {
  return (
    <div>
      <h4 className="mb-1 text-[12.5px] font-semibold text-ink">{facet.title}</h4>
      <div className="flex flex-wrap gap-1.5">
        {facet.options.length === 0 && facet.empty ? <span className="text-xs text-ink-faint">{facet.empty}</span> : null}
        {facet.options.map((option) => (
          <Button variant="bare" key={option.key} aria-pressed={option.on} onClick={option.onToggle} className={option.on ? CHIP_ACTIVE : CHIP}>
            <span className={facet.capitalize ? 'capitalize' : ''}>{option.label}</span> ({option.count})
          </Button>
        ))}
      </div>
    </div>
  )
}

export function FacetList({ facet }: { facet: Facet }) {
  return (
    <section>
      <h4 className="mb-1 flex h-6 items-center border-b border-line text-[12.5px] font-semibold text-ink">{facet.title}</h4>
      {facet.options.length === 0 && facet.empty ? <p className="py-1 text-xs text-ink-faint">{facet.empty}</p> : null}
      {facet.options.map((option) => (
        <Button
          variant="bare"
          key={option.key}
          aria-pressed={option.on}
          onClick={option.onToggle}
          className={`flex h-7 w-full items-center gap-2 rounded-sm px-1 text-left text-[13px] ${option.on ? 'text-ink' : 'text-ink-muted hover:text-ink'}`}
        >
          <span className={`grid size-3.5 shrink-0 place-items-center rounded-xs border-[1.5px] ${option.on ? 'border-accent bg-accent text-on-accent' : 'border-line-strong'}`}>
            {option.on ? <Icon name="check" size={10} /> : null}
          </span>
          <span className={`truncate ${facet.capitalize ? 'capitalize' : ''}`}>{option.label}</span>
          {option.count === undefined ? null : <span className="ml-auto font-mono text-xs text-ink-faint">{option.count}</span>}
        </Button>
      ))}
    </section>
  )
}
