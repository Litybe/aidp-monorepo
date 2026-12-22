import { Button } from '../../components/ui/Button'
import { Link } from '@tanstack/react-router'
import { setTheme, useTheme } from '../../lib/theme'
import { CARD_ACTION_PRIMARY, ChatCard } from './ChatCard'

/** `::theme`: switch between dark and light. */
export function ThemeCard() {
  const theme = useTheme()
  return (
    <ChatCard
      family="file"
      icon="bulb"
      title="Thème"
      meta="Sombre ou clair, pour toute l'application"
      actionsLabel="Thème"
      actions={([['dark', 'Sombre'], ['light', 'Clair']] as const).map(([id, label]) => (
        <Button key={id} aria-pressed={theme === id} size="sm" onClick={() => setTheme(id)}>
          {label}
        </Button>
      ))}
    />
  )
}

/** `::connections`: a pointer to the settings page. */
export function ConnectionsCard() {
  return (
    <ChatCard
      family="file"
      icon="settings"
      title="Connexions & configuration"
      meta="Fournisseurs, clés et réglages du daemon"
      actions={
        <Link to="/settings" className={CARD_ACTION_PRIMARY}>
          Ouvrir les paramètres
        </Link>
      }
    />
  )
}
