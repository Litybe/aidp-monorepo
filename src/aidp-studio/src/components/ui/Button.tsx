import { Button as ButtonPrimitive } from '@base-ui/react/button'
import { cn } from 'cn'
import { BUTTON, BUTTON_DANGER, BUTTON_GHOST, BUTTON_ICON, BUTTON_PRIMARY, BUTTON_SOFT } from './classes'

const PRESSED = 'aria-pressed:border-accent/45 aria-pressed:bg-accent-soft aria-pressed:text-accent'

const VARIANT = {
  primary: BUTTON_PRIMARY,
  secondary: `${BUTTON} ${PRESSED}`,
  soft: BUTTON_SOFT,
  ghost: BUTTON_GHOST,
  danger: BUTTON_DANGER,
  /** A square icon button: give it an `aria-label`. */
  icon: BUTTON_ICON,
  /** An entry of a menu. */
  menu: 'flex w-full items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-xs text-ink hover:bg-raised disabled:text-ink-faint disabled:hover:bg-transparent pointer-coarse:min-h-11',
  /** No look at all: a clickable row, card or tab that brings its own classes. */
  bare: '',
}
type Variant = keyof typeof VARIANT

const TEXT_SIZE = { xs: 'h-5 px-1.5 text-[11px]', sm: 'h-6 px-2 text-xs', md: '' }
/** `xs` fits inside a line of text, so it keeps its size on a touch screen. */
const ICON_SIZE = { xs: 'size-5 pointer-coarse:min-h-0 pointer-coarse:min-w-0', sm: 'size-6', md: 'size-7' }

type ButtonProps = Omit<ButtonPrimitive.Props, 'className'> & { className?: string; variant?: Variant; size?: 'xs' | 'sm' | 'md' }

/** The button of the Studio (shadcn/ui on Base UI, Studio tokens). `type="button"` unless told otherwise. */
export function Button({ className, variant = 'secondary', size = 'md', ...props }: ButtonProps) {
  const own = variant === 'bare' || variant === 'menu'
  const sizing = own ? '' : variant === 'icon' ? ICON_SIZE[size] : TEXT_SIZE[size]
  return <ButtonPrimitive className={variant === 'bare' ? className : cn(VARIANT[variant], sizing, className)} {...props} />
}
