import { useLayoutEffect, useRef } from 'react'
import { animate } from '../../lib/motion'

/** Where the marker of each group was when it left its item, and when. */
const last = new Map<string, { box: DOMRect; at: number }>()
const SAME_CHANGE_MS = 100

/** The mark of the chosen item (background, underline, dot), rendered inside it: it glides from the item chosen before in the same group. */
export function Marker({ group, className }: { group: string; className: string }) {
  const ref = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const from = last.get(group)
    last.delete(group)
    const to = el.getBoundingClientRect()
    if (from && performance.now() - from.at < SAME_CHANGE_MS && to.width > 0 && to.height > 0 && from.box.width > 0) {
      const move = `translate(${from.box.left - to.left}px, ${from.box.top - to.top}px) scale(${from.box.width / to.width}, ${from.box.height / to.height})`
      animate(el, [{ transform: move, transformOrigin: '0 0' }, { transform: 'none', transformOrigin: '0 0' }], 200)
    }
    return () => void last.set(group, { box: el.getBoundingClientRect(), at: performance.now() })
  }, [group])
  return <span ref={ref} aria-hidden="true" className={className} />
}
