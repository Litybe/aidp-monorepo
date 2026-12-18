import { useEffect, useState } from 'react'
import { DeskTerminal } from '../terminals/DeskTerminal'
import { termAvailable } from '../terminals/deskTerm'
import { sessionShell } from './sessionShell'

/** Terminal tab of the session panel: a shell in the session's folder (repo or worktree). Desk only. */
export function SessionTerminalPane({ sessionId, cwd, onSendToChat }: { sessionId: string; cwd: string | undefined; onSendToChat?: ((text: string) => void) | undefined }) {
  const [shell, setShell] = useState<number | null>(null)
  const [error, setError] = useState<string | null>(null)
  const available = termAvailable()
  useEffect(() => {
    if (!available || !cwd) return
    let live = true
    sessionShell(sessionId, cwd).then(
      (id) => live && setShell(id),
      (e: unknown) => live && setError(e instanceof Error ? e.message : String(e)),
    )
    return () => {
      live = false
    }
  }, [available, sessionId, cwd])
  if (!available) return <p className="p-3 text-xs text-ink-faint">Le terminal n'est disponible que dans l'application AIDP Desk.</p>
  if (!cwd) return <p className="p-3 text-xs text-ink-faint">Dossier de la session inconnu : impossible d'ouvrir un terminal.</p>
  if (error) return <p className="p-3 text-xs text-err" role="alert">Terminal : {error}</p>
  return shell === null ? <p className="p-3 text-xs text-ink-faint">Ouverture du terminal…</p> : <DeskTerminal id={shell} {...(onSendToChat ? { onSendToChat } : {})} />
}
