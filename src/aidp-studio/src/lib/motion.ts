/**
 * The motion of the app: short, one-shot, `transform` and `opacity` only (README « Performance »). Entrances are the `anim-*` classes of
 * index.css; this file holds what CSS cannot do. Without Web Animations (tests) or with reduced motion, every helper does nothing.
 */
const EASE = 'cubic-bezier(.2, .8, .2, 1)'

export const reducedMotion = (): boolean => window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches ?? false

export function animate(el: Element, frames: Keyframe[], duration: number, options: KeyframeAnimationOptions = {}): Animation | null {
  if (typeof el.animate !== 'function' || document.hidden || reducedMotion()) return null
  return el.animate(frames, { duration, easing: EASE, ...options })
}

/** Shows a still copy of an element above the page, where the element is or was, for one animation. */
function showCopy(copy: HTMLElement, box: { left: number; top: number; width: number; height: number }, frames: Keyframe[], duration: number): void {
  copy.classList.add('anim-copy')
  copy.inert = true
  copy.setAttribute('aria-hidden', 'true')
  Object.assign(copy.style, { left: `${box.left}px`, top: `${box.top}px`, width: `${box.width}px`, height: `${box.height}px` })
  document.body.append(copy)
  if (!animate(copy, frames, duration, { fill: 'forwards' })) return copy.remove()
  // A timer, not `onfinish`: a covered window draws no frame, so its animations never finish.
  setTimeout(() => copy.remove(), duration)
}

/** A ref that plays an exit: React removes the element at once, a copy of it leaves the screen. */
function leaving(frames: Keyframe[], duration: number) {
  return (el: HTMLElement | null): (() => void) | undefined => {
    if (!el) return undefined
    return () => {
      if (typeof el.animate !== 'function' || reducedMotion() || el.querySelector('iframe, canvas, video')) return
      const { left, top } = el.getBoundingClientRect()
      const box = { left, top, width: el.offsetWidth, height: el.offsetHeight }
      const copy = el.cloneNode(true) as HTMLElement
      const scrolled = [el, ...el.children].map((part) => part.scrollTop)
      // After the commit: an element still there was only given another ref.
      queueMicrotask(() => {
        if (el.isConnected) return
        showCopy(copy, box, frames, duration)
        ;[copy, ...copy.children].forEach((part, index) => (part.scrollTop = scrolled[index] ?? 0))
      })
    }
  }
}

export const leaveFade = leaving([{ opacity: 1 }, { opacity: 0 }], 120)
export const leavePop = leaving([{ opacity: 1 }, { opacity: 0, transform: 'scale(.97)' }], 90)
export const leaveDialog = leaving([{ opacity: 1 }, { opacity: 0, transform: 'translateY(6px)' }], 120)
export const leaveSheet = leaving([{ transform: 'none' }, { transform: 'translateY(100%)' }], 180)
export const leaveDrawer = leaving([{ transform: 'none' }, { transform: 'translateX(100%)' }], 180)
export const leaveToast = leaving([{ transform: 'none', opacity: 1 }, { transform: 'translateX(calc(100% + 1.25rem))', opacity: 0 }], 180)
export const leaveTab = leaving([{ transform: 'none', opacity: 1, transformOrigin: 'left' }, { transform: 'scaleX(.4)', opacity: 0, transformOrigin: 'left' }], 140)

/** The element moves from `from` (viewport box) to where it is now; the copy is not cut by scrolling columns. */
export function fly(el: HTMLElement, from: DOMRect): void {
  const now = el.getBoundingClientRect()
  const duration = 300
  if (!animate(el, [{ opacity: 0 }, { opacity: 0 }], duration)) return
  showCopy(el.cloneNode(true) as HTMLElement, now, [{ transform: `translate(${from.left - now.left}px, ${from.top - now.top}px)` }, { transform: 'none' }], duration)
}

/** Ref of a loading placeholder: what replaces it fades in. */
export function revealNext(el: HTMLElement | null): (() => void) | undefined {
  if (!el) return undefined
  return () => {
    const parent = el.parentElement
    if (!parent) return
    const before = new Set(parent.children)
    queueMicrotask(() => {
      if (el.isConnected) return
      for (const child of parent.children) if (!before.has(child)) animate(child, [{ opacity: 0 }, { opacity: 1 }], 160)
    })
  }
}

const SEND_MS = 240
let sentAt = -Infinity

/** Called when a message leaves the composer. */
export function markSent(): void {
  sentAt = performance.now()
}

/** How far the entrance of the message just sent is (ms), or null: the daemon's echo, which replaces the bubble, goes on from there. */
export function sentElapsed(): number | null {
  const elapsed = performance.now() - sentAt
  return elapsed < SEND_MS ? elapsed : null
}

/** Changes the theme behind a circle that grows from the click. */
export function sweep(change: () => void): void {
  if (typeof document.startViewTransition !== 'function' || document.hidden || reducedMotion()) return change()
  const click = window.event instanceof MouseEvent && window.event.clientX > 0 ? window.event : null
  const x = click?.clientX ?? window.innerWidth / 2
  const y = click?.clientY ?? window.innerHeight / 2
  const radius = Math.hypot(Math.max(x, window.innerWidth - x), Math.max(y, window.innerHeight - y))
  void document.startViewTransition(change).ready.then(
    () =>
      document.documentElement.animate(
        { clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
        { duration: 350, easing: 'ease-in-out', pseudoElement: '::view-transition-new(root)' },
      ),
    () => undefined,
  )
}

const isConversation = (path: string): boolean => /^\/sessions\/[^/]+/.test(path)

/** Phone: opening a conversation pushes it from the right, leaving it sends it back. */
export function conversationSlide(from: string | undefined, to: string): 'push' | 'pop' | null {
  if (from === undefined || isConversation(from) === isConversation(to)) return null
  return isConversation(to) ? 'push' : 'pop'
}

/** Takes the start screen of index.html away. */
export function hideSplash(): void {
  const splash = document.getElementById('splash')
  if (!splash) return
  if (!animate(splash, [{ opacity: 1 }, { opacity: 0 }], 180, { fill: 'forwards' })) return splash.remove()
  setTimeout(() => splash.remove(), 180)
}
