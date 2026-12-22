import type { ComponentProps } from 'react'
import { cn } from 'cn'
import { INPUT, SELECT } from './classes'

const STATES = 'disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-err pointer-coarse:min-h-11'

/** A one-line text field. */
export function TextInput({ className, ...props }: ComponentProps<'input'>) {
  return <input className={cn(INPUT, STATES, className)} {...props} />
}

/** A multi-line text field. */
export function TextArea({ className, ...props }: ComponentProps<'textarea'>) {
  return <textarea className={cn(INPUT, STATES, 'min-h-24', className)} {...props} />
}

/** A native select, so Android opens its own picker; `index.css` draws the chevron. */
export function Select({ className, ...props }: ComponentProps<'select'>) {
  return <select className={cn(SELECT, STATES, className)} {...props} />
}
