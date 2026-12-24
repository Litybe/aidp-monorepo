import { Component, type RefObject } from 'react'
import { animate, fly } from '../../lib/motion'

interface FlipProps {
  /** Holds the `[data-flip]` items, keyed by that attribute. */
  root: RefObject<HTMLElement | null>
  /** Positions are read only when this changes. */
  watch: unknown
}

type Spot = { box: DOMRect; group: string | null; left: number; top: number }

function spots(root: HTMLElement | null): Map<string, Spot & { el: HTMLElement }> {
  const found = new Map<string, Spot & { el: HTMLElement }>()
  for (const el of root?.querySelectorAll<HTMLElement>('[data-flip]') ?? []) {
    const group = el.closest<HTMLElement>('[data-flip-group]')
    const origin = group?.getBoundingClientRect()
    const box = el.getBoundingClientRect()
    found.set(el.dataset['flip'] ?? '', { el, box, group: group?.dataset['flipGroup'] ?? null, left: box.left - (origin?.left ?? 0), top: box.top - (origin?.top ?? 0) })
  }
  return found
}

/**
 * Items that moved slide from their old place; one that changed `[data-flip-group]` flies to the new group. Renders nothing.
 * A class: `getSnapshotBeforeUpdate` is the only place React lets read the page just before it changes.
 */
export class Flip extends Component<FlipProps> {
  override getSnapshotBeforeUpdate(previous: FlipProps): Map<string, Spot> | null {
    return previous.watch === this.props.watch || document.hidden ? null : spots(this.props.root.current)
  }

  override componentDidUpdate(_props: FlipProps, _state: unknown, before: Map<string, Spot> | null): void {
    if (!before?.size) return
    for (const [key, now] of spots(this.props.root.current)) {
      const old = before.get(key)
      if (!old) continue
      if (old.group !== now.group) fly(now.el, old.box)
      else if (old.left !== now.left || old.top !== now.top) animate(now.el, [{ transform: `translate(${old.left - now.left}px, ${old.top - now.top}px)` }, { transform: 'none' }], 220)
    }
  }

  override render() {
    return null
  }
}
