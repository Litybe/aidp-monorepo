import { Button } from './Button'
import { type KeyboardEvent, type ReactNode, useRef } from 'react'

export interface TabDef<Id extends string> {
  id: Id
  label: string
  /** Something in this tab needs a human: a small dot with an accessible label. */
  attention?: string | false | undefined
  /** Number shown after the label. */
  count?: number
}

const LOOK = {
  /** Choices in a frame. */
  boxed: {
    list: 'inline-flex max-w-full overflow-x-auto rounded-md border border-line bg-canvas p-0.5',
    tab: 'min-h-10 rounded px-3 text-xs aria-selected:bg-raised',
  },
  /** Underlined, above the content they switch. */
  underline: {
    list: 'flex shrink-0 gap-1 overflow-x-auto border-b border-line',
    tab: 'border-b-2 border-transparent px-3 py-1.5 text-[13px] aria-selected:border-accent pointer-coarse:min-h-11',
  },
  /** Filters with a count; they wrap. */
  filters: {
    list: 'flex flex-wrap gap-1',
    tab: 'h-7 rounded-sm border border-transparent px-2.5 text-xs aria-selected:border-line-strong aria-selected:bg-raised pointer-coarse:min-h-11',
  },
} as const

interface TabsProps<Id extends string> {
  tabs: readonly TabDef<Id>[]
  selected: Id
  onSelect: (id: Id) => void
  label: string
  look?: keyof typeof LOOK
  /** DOM id prefix, when a `TabPanel` points back at its tab. */
  idPrefix?: string
  className?: string
}

/** Horizontal tab bar: roving tabindex, Left/Right/Home/End move and select. */
export function Tabs<Id extends string>({ tabs, selected, onSelect, label, look = 'boxed', idPrefix, className = '' }: TabsProps<Id>) {
  const refs = useRef<(HTMLButtonElement | null)[]>([])
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const index = tabs.findIndex((tab) => tab.id === selected)
    const moves: Record<string, number> = {
      ArrowRight: (index + 1) % tabs.length,
      ArrowLeft: (index - 1 + tabs.length) % tabs.length,
      Home: 0,
      End: tabs.length - 1,
    }
    const next = moves[event.key]
    if (next === undefined) return
    event.preventDefault()
    const target = tabs[next]
    if (!target) return
    onSelect(target.id)
    refs.current[next]?.focus()
  }
  return (
    <div
      role="tablist"
      aria-label={label}
      onKeyDown={onKeyDown}
      className={`${LOOK[look].list} ${className}`}
    >
      {tabs.map((tab, index) => {
        const active = tab.id === selected
        return (
          <Button
            variant="bare"
            key={tab.id}
            ref={(element) => {
              refs.current[index] = element
            }}
            role="tab"
            id={idPrefix ? `${idPrefix}-tab-${tab.id}` : undefined}
            aria-selected={active}
            aria-controls={idPrefix ? `${idPrefix}-panel-${tab.id}` : undefined}
            tabIndex={active ? 0 : -1}
            className={`flex shrink-0 items-center gap-1.5 font-medium whitespace-nowrap text-ink-muted hover:text-ink aria-selected:text-ink ${LOOK[look].tab}`}
            onClick={() => onSelect(tab.id)}
          >
            {tab.label}
            {tab.count === undefined ? null : <span className="font-mono text-[11px] text-ink-faint tabular-nums">{tab.count}</span>}
            {tab.attention ? (
              <>
                <span aria-hidden="true" title={tab.attention} className="size-2 rounded-full bg-accent" />
                <span className="sr-only">{`(${tab.attention})`}</span>
              </>
            ) : null}
          </Button>
        )
      })}
    </div>
  )
}

export function TabPanel({ idPrefix, id, children }: { idPrefix: string; id: string; children: ReactNode }) {
  return (
    <div role="tabpanel" id={`${idPrefix}-panel-${id}`} aria-labelledby={`${idPrefix}-tab-${id}`} className="space-y-4">
      {children}
    </div>
  )
}
