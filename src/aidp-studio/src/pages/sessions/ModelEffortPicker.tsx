import { Button } from '../../components/ui/Button'
import { useState, type ReactNode } from 'react'
import type { ModelChoice } from '../../api/generated/ModelChoice'
import { favoritesFirst, toggleFavoriteModel, useUiPrefs } from '../../api/uiPrefs'
import { Icon } from '../../components/ui/Icon'
import { Popover, PopoverItem, POPOVER_TRIGGER } from '../../components/ui/Popover'
import { groupByProvider, shortModelLabel } from '../issue/stream'
import { EffortPicker } from './EffortPicker'

type Props = {
  choices: readonly ModelChoice[]
  /** Id of the active model, or null when it is not in `choices`. */
  modelId: string | null
  /** Label shown when `modelId` is not in `choices`. */
  fallbackLabel?: string | null
  efforts: readonly string[]
  effort: string
  disabled?: boolean
  /** Offers a « Par défaut » row: `onChangeModel('')` clears the choice. */
  allowDefault?: boolean
  onChangeModel: (id: string) => void
  onChangeEffort: (level: string) => void
  /** Reads the models again from their source. */
  onRefresh: () => void
  refreshing: boolean
  /** Shown above the models (the provider choice of a new conversation). */
  header?: ReactNode
  /** `quiet`: borderless trigger, panel right-aligned, a sheet on a phone (default `pill`: composer trigger). */
  variant?: 'pill' | 'quiet'
}

const labelOf = (choice: ModelChoice) => shortModelLabel(choice.label || choice.id)

/** Trigger + popover card (model list, effort slider) replacing the composer's two native selects. */
export function ModelEffortPicker({ choices, modelId, fallbackLabel, efforts, effort, disabled, allowDefault, onChangeModel, onChangeEffort, onRefresh, refreshing, header, variant = 'pill' }: Props) {
  const current = choices.find((choice) => choice.id === modelId)
  const name = current ? labelOf(current) : shortModelLabel(fallbackLabel ?? 'Modèle')
  const groups = groupByProvider(choices) ?? [{ provider: '', choices: [...choices] }]
  const favorites = useUiPrefs().favoriteModels
  // Without an explicit fold, only the group of the active model (or the only group) is open.
  const [folds, setFolds] = useState<Record<string, boolean>>({})
  const isOpen = (group: { provider: string; choices: readonly ModelChoice[] }) =>
    folds[group.provider] ?? (groups.length === 1 || group.choices.some((choice) => choice.id === modelId))
  const quiet = variant === 'quiet'
  return (
    <Popover
      label="Changer de modèle et d'effort"
      panelLabel="Modèle et effort"
      side="top"
      align={quiet ? 'right' : 'left'}
      sheet={quiet}
      disabled={disabled}
      panelClass="w-72 p-2"
      className={quiet ? POPOVER_TRIGGER : 'flex h-7 max-w-56 items-center gap-1.5 rounded-full border border-line bg-canvas px-2.5 text-xs text-ink-muted hover:bg-accent/10 hover:text-ink aria-expanded:bg-accent/15 aria-expanded:text-ink disabled:opacity-50 disabled:hover:bg-canvas pointer-coarse:h-11'}
      trigger={
        <>
          <span className="truncate">{name}</span>
          {effort ? (
            <>
              <span aria-hidden className="text-ink-faint">·</span>
              <span className={`shrink-0 ${effort === 'ultra' ? 'text-accent' : ''}`}>{effort}</span>
            </>
          ) : null}
          <Icon name="chevronDown" size={12} className="shrink-0" />
        </>
      }
    >
      {(close) => (
        <>
          {header}
          <div className="flex items-center justify-between px-1 pb-1 text-[10px] uppercase text-ink-faint">
            Modèle
            <Button variant="icon" size="sm" aria-label="Actualiser la liste des modèles" title="Actualiser la liste des modèles" aria-busy={refreshing} disabled={refreshing} onClick={onRefresh}>
              <Icon name="refresh" size={12} className={refreshing ? 'animate-spin' : ''} />
            </Button>
          </div>
          {choices.length > 0 ? (
          <div className={`overflow-y-auto ${quiet ? 'max-h-[min(15rem,22dvh)]' : 'max-h-60'}`}>
            {allowDefault ? (
              <PopoverItem
                label="Par défaut"
                selected={modelId === null}
                onClick={() => {
                  onChangeModel('')
                  close()
                }}
              />
            ) : null}
            {groups.map((group) => {
              const folded = group.provider !== '' && !isOpen(group)
              return (
                <div key={group.provider}>
                  {group.provider ? (
                    <Button
                      variant="bare"
                      aria-expanded={!folded}
                      onClick={() => setFolds((current) => ({ ...current, [group.provider]: !isOpen(group) }))}
                      className="flex w-full items-center gap-1 rounded-md px-2 pt-1 text-left text-[10px] uppercase text-ink-faint hover:text-ink"
                    >
                      <Icon name={folded ? 'chevronRight' : 'chevronDown'} size={10} />
                      <span>{group.provider}</span>
                      <span className="ml-auto">{group.choices.length}</span>
                    </Button>
                  ) : null}
                  {folded
                    ? null
                    : favoritesFirst(group.choices, favorites).map((choice) => {
                        const active = choice.id === modelId
                        const starred = favorites.includes(choice.id)
                        return (
                          <div key={choice.id} className={`flex items-center rounded-md hover:bg-accent/10 ${active ? 'bg-accent/15' : ''}`}>
                            <Button
                              variant="bare"
                              aria-pressed={active}
                              onClick={() => {
                                onChangeModel(choice.id)
                                close()
                              }}
                              className={`flex min-w-0 flex-1 items-center justify-between gap-2 px-2 py-1.5 text-left text-xs ${active ? 'font-medium text-ink' : 'text-ink-muted'}`}
                            >
                              <span className="truncate">{labelOf(choice)}</span>
                              {active ? <span aria-hidden>✓</span> : null}
                            </Button>
                            <Button
                              variant="bare"
                              aria-pressed={starred}
                              aria-label={starred ? `Retirer ${labelOf(choice)} des favoris` : `Ajouter ${labelOf(choice)} aux favoris`}
                              title={starred ? 'Retirer des favoris' : 'Ajouter aux favoris'}
                              onClick={() => toggleFavoriteModel(choice.id)}
                              className={`px-2 py-1.5 text-xs ${starred ? 'text-accent' : 'text-ink-faint hover:text-ink'}`}
                            >
                              {starred ? '★' : '☆'}
                            </Button>
                          </div>
                        )
                      })}
                </div>
              )
            })}
          </div>
          ) : null}
          {efforts.length > 0 ? (
            <>
              <div className="my-2 border-t border-line" />
              <EffortPicker key={modelId} efforts={efforts} effort={effort} defaultEffort={current?.defaultEffort} onChange={onChangeEffort} />
            </>
          ) : null}
        </>
      )}
    </Popover>
  )
}
