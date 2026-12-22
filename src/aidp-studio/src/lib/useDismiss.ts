import { useEffect, useRef, type RefObject } from 'react'

/** While `active`, a press outside `root` or Escape calls `onClose`. */
export function useDismiss(root: RefObject<HTMLElement | null>, active: boolean, onClose: () => void): void {
  const latest = useRef(onClose)
  useEffect(() => {
    latest.current = onClose
  })
  useEffect(() => {
    if (!active) return
    const onDown = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) latest.current()
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') latest.current()
    }
    document.addEventListener('mousedown', onDown)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('mousedown', onDown)
      document.removeEventListener('keydown', onKey)
    }
  }, [root, active])
}
