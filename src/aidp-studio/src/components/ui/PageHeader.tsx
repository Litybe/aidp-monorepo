import type { ReactNode } from 'react'
import { useIsMobile } from '../../lib/media'

interface PageHeaderProps {
  title: ReactNode
  /** One line under the title: what the page shows, a count, a state. */
  subtitle?: ReactNode
  /** Right side: filters, actions. */
  children?: ReactNode
  className?: string
}

/**
 * Page sub-header: on desktop the TopBar already renders the visible title, so we keep only
 * an sr-only h1 plus subtitle/actions; on mobile TopBar omits the title, so h1 is visible.
 */
export function PageHeader({ title, subtitle, children, className = '' }: PageHeaderProps) {
  const mobile = useIsMobile()
  if (!mobile && !subtitle && !children) {
    return <h1 className="sr-only">{title}</h1>
  }
  return (
    <header className={`flex flex-wrap items-center justify-between gap-x-4 gap-y-2 ${className}`}>
      <div className="min-w-0">
        <h1 className={mobile ? 'font-serif text-[22px] leading-tight font-medium tracking-[-0.005em] text-ink' : 'sr-only'}>{title}</h1>
        {subtitle ? <p className="text-sm text-ink-faint">{subtitle}</p> : null}
      </div>
      {children ? <div className="flex flex-wrap items-center gap-2">{children}</div> : null}
    </header>
  )
}
