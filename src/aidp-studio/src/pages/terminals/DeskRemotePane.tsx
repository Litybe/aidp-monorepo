import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useState, useSyncExternalStore } from 'react'
import { closeTerminal, terminalKeys, type DaemonTerminal } from '../../api/terminals'
import { BUTTON, BUTTON_DANGER } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'
import { DeskTerminal } from './DeskTerminal'
import { attachRemote, closeTab, getFrame, releaseRemote, subscribeFrame } from './deskTerm'

/** Desk replacement of `TerminalPane`: the daemon terminal drawn by the shell's own grid. */
export function DeskRemotePane({ terminal, onClose }: { terminal: DaemonTerminal; onClose?: (() => void) | undefined }) {
  const queryClient = useQueryClient()
  const [id, setId] = useState<number | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    void attachRemote(terminal.id, terminal.title, terminal.cwd, false).then(
      (rid) => live && setId(rid),
      (e: unknown) => live && setError(e instanceof Error ? e.message : String(e)),
    )
    return () => {
      live = false
      setId(null)
      releaseRemote(terminal.id)
    }
  }, [terminal.id, terminal.title, terminal.cwd])
  const frame = useSyncExternalStore(subscribeFrame(id ?? -1), () => getFrame(id ?? -1))
  const alive = terminal.alive && !frame?.dead

  const stop = async () => {
    if (id !== null) await closeTab(id, true).catch(() => undefined)
    else await closeTerminal(terminal.id).catch(() => undefined)
    void queryClient.invalidateQueries({ queryKey: terminalKeys.all })
    onClose?.()
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 rounded-card border border-line bg-card p-3">
      <header className="flex shrink-0 items-center gap-2">
        <span className="min-w-0 flex-1 truncate text-sm font-semibold text-ink">{terminal.title}</span>
        {terminal.provider ? <Pill tone="muted">{terminal.provider}</Pill> : null}
        <Pill tone={alive ? 'ok' : 'muted'} dot>
          {alive ? 'en ligne' : 'terminé'}
        </Pill>
        <button type="button" className={`${BUTTON_DANGER} px-2 py-1 text-xs`} onClick={() => void stop()}>
          Arrêter
        </button>
        {onClose ? (
          <button type="button" className={`${BUTTON} size-8 shrink-0 px-0`} aria-label="Fermer le panneau terminal" onClick={onClose}>
            <Icon name="x" size={14} />
          </button>
        ) : null}
      </header>
      <p className="shrink-0 truncate text-xs text-ink-faint">{terminal.cwd}</p>
      <div className="min-h-0 flex-1">
        {id !== null ? <DeskTerminal id={id} /> : <p className="text-xs text-ink-faint">{error ?? 'Connexion au terminal…'}</p>}
      </div>
    </div>
  )
}
