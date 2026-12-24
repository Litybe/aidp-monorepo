/**
 * Shared class strings: Direction C (« Carnet de Bord ») tokens, 2-6 px radii, 1 px borders.
 */

/** A content card: surface, hairline border, 6 px rounded corners. */
export const CARD = 'rounded-card border border-line bg-card p-4'
/** A card title (h2). */
export const H2 = 'mb-3 flex items-center gap-2 text-sm font-semibold text-ink'
/** A section label (h3, uppercase). */
export const H3 = 'text-[11px] font-semibold uppercase tracking-wider text-ink-faint'

export const INPUT =
  'rounded-sm border border-line-strong bg-card px-2.5 py-1.5 text-sm text-ink placeholder:text-ink-faint hover:border-ink-faint focus:border-accent'
export const SELECT = `${INPUT} cursor-pointer pr-8`

/** A control that gives way under the press; the `after` keeps its edges clickable while it is smaller. */
export const PRESS = 'transition-[color,background-color,border-color,scale,translate] duration-120 active:translate-y-px active:scale-96 active:after:absolute active:after:-inset-2 active:after:content-[""]'

const BUTTON_BASE =
  `inline-flex h-7 items-center justify-center gap-1.5 rounded-sm border px-3 text-[13px] font-medium whitespace-nowrap ${PRESS} disabled:pointer-events-none disabled:opacity-40 disabled:text-ink-faint pointer-coarse:min-h-11 pointer-coarse:min-w-11`
export const BUTTON = `${BUTTON_BASE} border-line-strong bg-card text-ink hover:bg-raised`
export const BUTTON_PRIMARY = `${BUTTON_BASE} border-accent bg-accent text-on-accent hover:brightness-105 active:brightness-95`
export const BUTTON_SOFT = `${BUTTON_BASE} border-accent/40 bg-accent-soft text-accent hover:bg-accent/25`
export const BUTTON_DANGER = `${BUTTON_BASE} border-err/50 bg-err/10 text-err hover:bg-err/20`
export const BUTTON_GHOST = `${BUTTON_BASE} border-transparent bg-transparent text-ink-muted hover:bg-raised hover:text-ink`

/** Text link: 44 px touch target on a coarse pointer, unchanged with a mouse. */
export const TOUCH_LINK = 'pointer-coarse:inline-flex pointer-coarse:min-h-11 pointer-coarse:min-w-11 pointer-coarse:items-center'

/** A small badge without background or border (glyph + label, Direction C). */
export const PILL = 'inline-flex items-center gap-1.5 text-[11px] font-medium whitespace-nowrap'

export type Tone = 'ok' | 'warn' | 'danger' | 'muted' | 'accent'

/** Text colour per tone: no pastel pill fills. */
export const PILL_TONE: Record<Tone, string> = {
  ok: 'text-ok',
  warn: 'text-warn',
  danger: 'text-err',
  muted: 'text-ink-muted',
  accent: 'text-accent',
}

export const DOT_TONE: Record<Tone, string> = {
  ok: 'bg-ok',
  warn: 'bg-warn',
  danger: 'bg-err',
  muted: 'bg-ink-faint',
  accent: 'bg-accent',
}

/** A square icon link; an icon button is `<Button variant="icon">`. */
export const BUTTON_ICON = `${BUTTON_GHOST} w-7 shrink-0 px-0 aria-pressed:bg-raised aria-pressed:text-ink aria-expanded:bg-raised aria-expanded:text-ink`

/** Surface of what floats above the page: menus and popovers. */
export const POPUP = 'anim-pop origin-(--transform-origin) rounded-card border border-line-strong bg-card text-ink shadow-[var(--shadow-popover)] outline-none'
/** An entry of a menu, as a button or as a `MenuItem`. */
export const MENU_ITEM =
  'flex w-full items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-xs text-ink hover:bg-raised data-highlighted:bg-raised disabled:text-ink-faint disabled:hover:bg-transparent data-disabled:bg-transparent data-disabled:text-ink-faint pointer-coarse:min-h-11'
