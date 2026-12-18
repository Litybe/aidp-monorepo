import { Link } from '@tanstack/react-router'
import { setTheme, useTheme } from '../../lib/theme'

const CARD = 'my-2 flex max-w-xl flex-col gap-2 rounded-card border border-line bg-card p-3 text-sm'

/** `::theme`: switch between dark and light. */
export function ThemeCard() {
  const theme = useTheme()
  return (
    <div className={CARD}>
      <span className="font-medium text-ink">Thème</span>
      <div role="group" aria-label="Thème" className="flex gap-2">
        {([['dark', 'Sombre'], ['light', 'Clair']] as const).map(([id, label]) => (
          <button key={id} type="button" aria-pressed={theme === id} className={`rounded-sm border border-line px-2 py-0.5 text-xs pointer-coarse:min-h-11 ${theme === id ? 'text-accent' : 'text-ink-muted hover:text-ink'}`} onClick={() => setTheme(id)}>{label}</button>
        ))}
      </div>
    </div>
  )
}

/** `::connections`: a pointer to the settings page. */
export function ConnectionsCard() {
  return (
    <div className={CARD}>
      <span className="font-medium text-ink">Connexions &amp; configuration</span>
      <span className="text-xs text-ink-muted">Fournisseurs, clés et réglages du daemon.</span>
      <Link to="/settings" className="self-start rounded-sm border border-line px-2 py-0.5 text-xs text-accent hover:underline">Ouvrir les paramètres</Link>
    </div>
  )
}
