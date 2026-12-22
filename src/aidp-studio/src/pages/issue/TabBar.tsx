import { Button } from '../../components/ui/Button'
import { type KeyboardEvent, type ReactNode, useRef } from 'react'

export interface TabDef<Id extends string> {
  id: Id
  label: string
  /** Something in this tab needs a human: a small dot with an accessible label. */
  attention?: string | false | undefined
}

interface TabBarProps<Id extends string> {
  tabs: readonly TabDef<Id>[]
  selected: Id
  onSelect: (id: Id) => void
  label: string
  /** DOM id prefix, so `tabpanel` can point back at its tab. */
  idPrefix: string
}

/** Horizontal tab bar: roving tabindex, Left/Right/Home/End move and select. */
export function TabBar<Id extends string>({ tabs, selected, onSelect, label, idPrefix }: TabBarProps<Id>) {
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
      className="inline-flex max-w-full overflow-x-auto rounded-md border border-line bg-canvas p-0.5"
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
            id={`${idPrefix}-tab-${tab.id}`}
            aria-selected={active}
            aria-controls={`${idPrefix}-panel-${tab.id}`}
            tabIndex={active ? 0 : -1}
            className={`flex min-h-10 shrink-0 items-center gap-1.5 rounded px-3 text-xs font-medium ${active ? 'bg-raised text-ink' : 'text-ink-muted hover:text-ink'}`}
            onClick={() => onSelect(tab.id)}
          >
            {tab.label}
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
