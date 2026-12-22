import { useState, type ReactNode } from 'react'
import { applyColorToSessions, setProjectAppearance, setSessionAppearance, useUiPrefs, type SessionAppearance } from '../api/uiPrefs'
import { Button } from './ui/Button'
import { Icon } from './ui/Icon'
import { Menu, MenuItem } from './ui/Menu'
import { AnchoredPopover } from './ui/Popover'
import { SESSION_COLORS, SESSION_ICONS } from './Sidebar'

/** Hands its parent element to `children`, as the anchor of a menu or of a popover. */
function ParentAnchor({ children }: { children: (anchor: Element) => ReactNode }) {
  const [anchor, setAnchor] = useState<Element | null>(null)
  return (
    <>
      <span hidden ref={(el) => setAnchor(el?.parentElement ?? null)} />
      {anchor ? children(anchor) : null}
    </>
  )
}

/** Small popover: pick the colour and the icon of a session or of a project. */
export function AppearancePopover({ id, scope = 'session', sessionIds, onClose }: { id: string; scope?: 'session' | 'project'; sessionIds?: readonly string[]; onClose: () => void }) {
  const prefs = useUiPrefs()
  const isProject = scope === 'project'
  const appearance = (isProject ? prefs.projectAppearance : prefs.sessionAppearance)[id] ?? {}
  const apply = (next: SessionAppearance) => {
    if (!isProject) return setSessionAppearance(id, next)
    setProjectAppearance(id, next)
    // A project colour is uniform: it reaches the project's visible sessions.
    if (next.color !== appearance.color && sessionIds?.length) applyColorToSessions(sessionIds, next.color)
  }
  return (
    <ParentAnchor>
      {(anchor) => (
        <AnchoredPopover label={isProject ? 'Apparence du projet' : 'Apparence de la session'} anchor={anchor} onClose={onClose} className="w-48 p-2 font-sans not-italic">
          <div className="px-0.5 pb-1 text-[10px] uppercase text-ink-faint">Couleur</div>
          <div className="flex flex-wrap gap-1.5">
            {Object.entries(SESSION_COLORS).map(([name, hex]) => (
              <Button
                variant="bare"
                key={name}
                aria-label={`Couleur ${name}`}
                aria-pressed={appearance.color === name}
                onClick={() => apply({ ...appearance, color: appearance.color === name ? undefined : name })}
                className={`size-5 rounded-full border-2 ${appearance.color === name ? 'border-ink' : 'border-transparent'}`}
                style={{ backgroundColor: hex }}
              />
            ))}
          </div>
          <div className="px-0.5 pt-2 pb-1 text-[10px] uppercase text-ink-faint">Icône</div>
          <div className="flex flex-wrap gap-1">
            {SESSION_ICONS.map((name) => (
              <Button
                key={name}
                aria-label={`Icône ${name}`}
                aria-pressed={appearance.icon === name}
                onClick={() => apply({ ...appearance, icon: appearance.icon === name ? undefined : name })}
                variant="icon"
                className={appearance.icon === name ? 'bg-raised text-ink' : ''}
              >
                <Icon name={name} size={14} />
              </Button>
            ))}
          </div>
          <Button variant="bare" onClick={() => apply({})} className="mt-2 w-full rounded-sm px-1 py-1 text-left text-xs text-ink-faint hover:bg-raised hover:text-ink">
            Réinitialiser
          </Button>
        </AnchoredPopover>
      )}
    </ParentAnchor>
  )
}

/** Right-click / `…` menu of a session: rename, appearance, archive, delete. */
export function SessionMenu({ onClose, onRename, onAppearance, onArchive, onDelete }: { onClose: () => void; onRename?: (() => void) | undefined; onAppearance: () => void; onArchive: () => void; onDelete: () => void }) {
  return (
    <ParentAnchor>
      {(anchor) => (
        <Menu label="Actions de la session" anchor={anchor} onClose={onClose} className="w-40">
          {onRename ? <MenuItem onClick={onRename}>Renommer</MenuItem> : null}
          <MenuItem onClick={onAppearance}>Apparence</MenuItem>
          <MenuItem onClick={onArchive}>Archiver</MenuItem>
          <MenuItem danger onClick={onDelete}>Supprimer</MenuItem>
        </Menu>
      )}
    </ParentAnchor>
  )
}
