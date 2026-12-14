import { useNavigate } from '@tanstack/react-router'
import { memo, useState } from 'react'
import { useChatSessions } from '../../api/f1queries'
import type { UnityConsoleEntry } from '../../api/generated/UnityConsoleEntry'
import { Async } from '../../components/Async'
import { StatusDot } from '../../components/StatusDot'
import { BUTTON, CARD, H2, INPUT, SELECT } from '../../components/ui/classes'
import { useUnityConsole } from './queries'
import { formatConsoleErrorForAgent, queueComposerDraft } from './unityConsole'

const LEVELS = [
  { id: 'all', label: 'Tout' },
  { id: 'error', label: 'Erreurs' },
  { id: 'warning', label: 'Avertissements' },
] as const

function toneOf(level: UnityConsoleEntry['level']): 'danger' | 'warn' | 'muted' {
  if (level === 'error') return 'danger'
  if (level === 'warning') return 'warn'
  return 'muted'
}

export const UnityConsoleCard = memo(function UnityConsoleCard() {
  const navigate = useNavigate()
  const [level, setLevel] = useState<'all' | 'error' | 'warning'>('all')
  const [filter, setFilter] = useState('')
  const [selectedSession, setSelectedSession] = useState<string>('')
  const consoleQuery = useUnityConsole(level)
  const sessionsQuery = useChatSessions()
  const sessions = sessionsQuery.data ?? []
  const activeSessions = sessions.filter((s) => s.status === 'running' || s.status === 'waiting_user' || s.status === 'starting')
  const targetList = activeSessions.length > 0 ? activeSessions : sessions
  const chosenSessionId = selectedSession && targetList.some((s) => s.id === selectedSession) ? selectedSession : (targetList[0]?.id ?? '')

  const sendToAgent = (entry: UnityConsoleEntry) => {
    if (!chosenSessionId) return
    queueComposerDraft(chosenSessionId, formatConsoleErrorForAgent(entry))
    void navigate({ to: '/sessions/$id', params: { id: chosenSessionId } })
  }

  const needle = filter.trim().toLowerCase()

  return (
    <section className={CARD} aria-label="Console Unity">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <h2 className={`${H2} mb-0`}>Console Unity</h2>
        <div className="flex flex-wrap items-center gap-2">
          {LEVELS.map((item) => (
            <button
              key={item.id}
              type="button"
              aria-pressed={level === item.id}
              className={`rounded-sm border px-2.5 py-1 text-xs font-medium transition-colors pointer-coarse:min-h-11 ${
                level === item.id ? 'border-accent bg-accent-soft text-accent' : 'border-line-strong bg-card text-ink-muted hover:bg-raised'
              }`}
              onClick={() => setLevel(item.id)}
            >
              {item.label}
            </button>
          ))}
          <button type="button" className={BUTTON} onClick={() => void consoleQuery.refetch()}>
            Actualiser
          </button>
        </div>
      </div>
      <div className="mb-3 flex flex-wrap items-center gap-2">
        <input
          type="search"
          aria-label="Filtrer la console Unity"
          placeholder="Filtrer par message, fichier…"
          className={`${INPUT} min-w-48 flex-1`}
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
        />
        {targetList.length > 0 ? (
          <select
            aria-label="Session cible"
            className={`${SELECT} max-w-64`}
            value={chosenSessionId}
            onChange={(e) => setSelectedSession(e.target.value)}
          >
            {targetList.map((s) => (
              <option key={s.id} value={s.id}>
                {s.title || s.id}
              </option>
            ))}
          </select>
        ) : null}
      </div>
      <Async query={consoleQuery} what="Console Unity">
        {(data) => {
          const visible = needle
            ? data.entries.filter(
                (e) =>
                  e.message.toLowerCase().includes(needle) ||
                  (e.file ?? '').toLowerCase().includes(needle) ||
                  (e.stack ?? '').toLowerCase().includes(needle),
              )
            : data.entries
          if (visible.length === 0) {
            return <p className="text-xs text-ink-muted">Aucune entrée console correspondante.</p>
          }
          return (
            <ul className="flex max-h-96 flex-col gap-2 overflow-auto">
              {visible.map((entry) => (
                <li key={entry.id} className="rounded-sm border border-line bg-canvas p-2.5 text-xs">
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div className="min-w-[min(100%,14rem)] flex-1 space-y-1">
                      <p className="flex flex-wrap items-center gap-x-2 gap-y-0.5 font-mono text-ink">
                        <StatusDot tone={toneOf(entry.level)} />
                        {entry.file ? (
                          <span className="break-all text-accent">
                            {entry.file}
                            {entry.line != null ? `:${entry.line}` : ''}
                          </span>
                        ) : null}
                        <span className="text-ink-faint">[{entry.source}]</span>
                      </p>
                      <p className="break-words font-mono text-ink-soft">{entry.message}</p>
                    </div>
                    <button
                      type="button"
                      className={BUTTON}
                      disabled={!chosenSessionId}
                      title={chosenSessionId ? "Insérer l'erreur dans le composeur de la session choisie" : 'Aucune session disponible'}
                      onClick={() => sendToAgent(entry)}
                    >
                      Envoyer à l'agent
                    </button>
                  </div>
                  {entry.stack ? (
                    <details className="mt-1.5">
                      <summary className="inline-flex cursor-pointer items-center text-[11px] pointer-coarse:min-h-11 text-ink-muted">Pile d'appels</summary>
                      <pre className="mt-1 overflow-auto rounded-xs bg-card p-2 font-mono text-[11px] text-ink-faint">{entry.stack}</pre>
                    </details>
                  ) : null}
                </li>
              ))}
            </ul>
          )
        }}
      </Async>
    </section>
  )
})
