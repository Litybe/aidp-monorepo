import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { closeTerminal, sendTerminalInput, terminalKeys, useTerminalStream, type DaemonTerminal } from '../../api/terminals'
import { DictationButton } from '../../components/DictationButton'
import { appendText } from '../../components/useDictation'
import { BUTTON, BUTTON_DANGER, BUTTON_PRIMARY, INPUT } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'

export function TerminalPane({
  terminal,
  onClose,
}: {
  terminal: DaemonTerminal
  onClose?: () => void
}) {
  const queryClient = useQueryClient()
  const { output, exited } = useTerminalStream(terminal.id)
  const [line, setLine] = useState('')
  const preRef = useRef<HTMLPreElement>(null)
  const alive = exited === undefined ? terminal.alive : false

  const send = useMutation({
    retry: false,
    mutationFn: (text: string) => sendTerminalInput(terminal.id, text),
  })
  const kill = useMutation({
    retry: false,
    mutationFn: () => closeTerminal(terminal.id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: terminalKeys.all })
      onClose?.()
    },
  })

  useEffect(() => {
    const el = preRef.current
    if (el) el.scrollTop = el.scrollHeight
  }, [output])

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 rounded-card border border-line bg-card p-3">
      <header className="flex shrink-0 items-center gap-2">
        <span className="min-w-0 flex-1 truncate text-sm font-semibold text-ink">{terminal.title}</span>
        {terminal.provider ? <Pill tone="muted">{terminal.provider}</Pill> : null}
        <Pill tone={alive ? 'ok' : 'muted'} dot>
          {alive ? 'en ligne' : `terminé${exited !== undefined && exited !== null ? ` (${exited})` : ''}`}
        </Pill>
        {alive ? (
          <button type="button" className={`${BUTTON} px-2 py-1 text-xs`} onClick={() => send.mutate('\x03')} title="Envoyer Ctrl+C">
            Ctrl+C
          </button>
        ) : null}
        <button type="button" className={`${BUTTON_DANGER} px-2 py-1 text-xs`} disabled={kill.isPending} onClick={() => kill.mutate()}>
          Arrêter
        </button>
        {onClose ? (
          <button type="button" className={`${BUTTON} size-8 shrink-0 px-0`} aria-label="Fermer le panneau terminal" onClick={onClose}>
            <Icon name="x" size={14} />
          </button>
        ) : null}
      </header>
      <p className="shrink-0 truncate text-xs text-ink-faint">{terminal.cwd}</p>
      <pre ref={preRef} className="min-h-0 flex-1 overflow-auto whitespace-pre-wrap break-words rounded border border-line bg-canvas p-2.5 font-mono text-xs text-ink-soft">
        {output || 'En attente de sortie…'}
      </pre>
      <form
        className="flex shrink-0 gap-2"
        onSubmit={(event) => {
          event.preventDefault()
          if (!alive) return
          send.mutate(`${line}\r`)
          setLine('')
        }}
      >
        <input
          type="text"
          aria-label="Commande terminal"
          placeholder={alive ? 'Commande ou réponse (Entrée)…' : 'Terminal arrêté'}
          disabled={!alive}
          className={`${INPUT} min-h-10 min-w-0 flex-1 font-mono text-xs`}
          value={line}
          onChange={(event) => setLine(event.target.value)}
        />
        {alive ? <DictationButton onAppend={(t) => setLine((v) => appendText(v, t))} /> : null}
        <button type="submit" className={`${BUTTON_PRIMARY} min-h-10 text-xs`} disabled={!alive || send.isPending}>
          Envoyer
        </button>
      </form>
    </div>
  )
}
