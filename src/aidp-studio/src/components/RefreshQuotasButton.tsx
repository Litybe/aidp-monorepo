import { memo } from 'react'
import { useRefreshQuotas } from '../api/queries'
import { Button } from './ui/Button'
import { Icon } from './ui/Icon'

interface RefreshQuotasButtonProps {
  /** `label`: secondary button with text (Budget header, mobile sheet); `icon`: icon-only (Home, bottom bar). */
  mode?: 'label' | 'icon'
  size?: 'xs' | 'sm' | 'md'
  className?: string
}

/** Forces a live re-probe of every provider quota via `POST /api/usage/provider-quotas/refresh`. */
export const RefreshQuotasButton = memo(function RefreshQuotasButton({ mode = 'icon', size = 'sm', className }: RefreshQuotasButtonProps) {
  const { mutate, isPending } = useRefreshQuotas()
  const onClick = () => {
    if (!isPending) mutate()
  }
  if (mode === 'label') {
    return (
      <Button
        variant="secondary"
        size="sm"
        aria-label="Actualiser les quotas"
        title="Forcer une relecture immédiate des quotas"
        aria-busy={isPending}
        disabled={isPending}
        onClick={onClick}
        className={className}
      >
        <Icon name="refresh" size={12} className={isPending ? 'animate-spin' : ''} />
        <span>{isPending ? 'Actualisation…' : 'Actualiser'}</span>
      </Button>
    )
  }
  return (
    <Button
      variant="icon"
      size={size}
      aria-label="Actualiser les quotas"
      title="Actualiser les quotas"
      aria-busy={isPending}
      disabled={isPending}
      onClick={onClick}
      className={className}
    >
      <Icon name="refresh" size={12} className={isPending ? 'animate-spin' : ''} />
    </Button>
  )
})
