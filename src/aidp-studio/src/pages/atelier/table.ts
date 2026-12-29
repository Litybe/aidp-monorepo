/** Classes of the Atelier lists: a grid from `lg`, wrapped cards below (the first cell takes its own line). */
export const TABLE = 'rounded-card border border-line bg-panel'
export const ROW = 'relative flex flex-wrap items-center gap-x-3 gap-y-1.5 border-t border-line px-3 py-2.5 first:border-t-0 lg:grid lg:min-h-11 lg:py-1'
export const HEAD = 'hidden gap-x-3 px-3 py-1.5 text-[11px] tracking-wider text-ink-faint uppercase lg:grid'
/** The name of a row: its click area covers the whole row, under the other controls. */
export const OPENER = 'min-w-0 basis-full truncate text-left after:absolute after:inset-0 lg:basis-auto'
export const DETAIL = 'border-t border-dashed border-line bg-card px-3 py-2 text-xs break-words text-ink-soft'
export const TAG = 'rounded-xs border border-line-strong px-1.5 font-mono text-[11px] whitespace-nowrap text-ink-muted'
