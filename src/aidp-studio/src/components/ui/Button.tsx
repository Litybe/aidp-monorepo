import { Button as ButtonPrimitive } from '@base-ui/react/button'
import { cva, type VariantProps } from 'class-variance-authority'
import { cn } from 'cn'

const buttonVariants = cva('disabled:pointer-events-none disabled:opacity-40', {
  variants: {
    variant: {
      primary: 'border-accent bg-accent text-on-accent hover:brightness-105 active:brightness-95',
      secondary: 'border-line-strong bg-card text-ink hover:bg-raised',
      soft: 'border-accent/40 bg-accent-soft text-accent hover:bg-accent/25',
      ghost: 'border-transparent bg-transparent text-ink-muted hover:bg-raised hover:text-ink',
      danger: 'border-err/50 bg-err/10 text-err hover:bg-err/20',
      /** No look at all: a clickable row or card that brings its own classes. */
      bare: '',
    },
    size: { sm: 'h-6 px-2 text-xs', md: 'h-7 px-3 text-[13px]' },
  },
  compoundVariants: [
    {
      variant: ['primary', 'secondary', 'soft', 'ghost', 'danger'],
      className: 'inline-flex items-center justify-center gap-1.5 rounded-sm border font-medium whitespace-nowrap transition-colors duration-120 pointer-coarse:min-h-11 pointer-coarse:min-w-11',
    },
  ],
})

type ButtonProps = Omit<ButtonPrimitive.Props, 'className'> & Omit<VariantProps<typeof buttonVariants>, 'size'> & { className?: string; size?: 'sm' | 'md' }

/** The button of the Studio (shadcn/ui on Base UI, Studio tokens). `type="button"` unless told otherwise. */
export function Button({ className, variant = 'secondary', size = 'md', ...props }: ButtonProps) {
  return <ButtonPrimitive className={cn(buttonVariants({ variant, size: variant === 'bare' ? null : size }), className)} {...props} />
}
