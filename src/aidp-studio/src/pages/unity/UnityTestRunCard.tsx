import { TextInput } from '../../components/ui/Fields'
import { Button } from '../../components/ui/Button'
import { memo, useState } from 'react'
import { StatusDot } from '../../components/StatusDot'
import { CARD, H2 } from '../../components/ui/classes'
import { ApiError } from '../../api/client'
import { useUnityTestRun } from './queries'
import { testRunSummary, type TestMode } from './testRun'

const MODES: { id: TestMode; label: string }[] = [
  { id: 'EditMode', label: 'Lancer EditMode' },
  { id: 'PlayMode', label: 'Lancer PlayMode' },
]

/** « Tests Unity »: EditMode/PlayMode through the TestGate bridge. Entering Play Mode by hand has no bridge yet. */
export const UnityTestRunCard = memo(function UnityTestRunCard() {
  const [filter, setFilter] = useState('')
  const { start, result, started } = useUnityTestRun()
  const reply = result.data
  const done = reply && !reply.pending && reply.result ? reply.result : null
  const summary = done ? testRunSummary(done) : null
  const running = start.isPending || (started !== null && !done && !result.isError)
  const locked = start.error instanceof ApiError && start.error.status === 409

  return (
    <section className={CARD} aria-label="Tests Unity">
      <h2 className={H2}>Tests Unity</h2>
      <div className="mb-3 flex flex-wrap items-center gap-2">
        <TextInput
          type="text"
          aria-label="Filtre de tests"
          placeholder="Noms complets séparés par « ; » (vide = toute la suite)"
          className="min-w-48 flex-1"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
        />
        {MODES.map((m) => (
          <Button key={m.id} disabled={running} onClick={() => start.mutate({ mode: m.id, filter })}>
            {m.label}
          </Button>
        ))}
      </div>
      {locked ? (
        <p role="alert" className="text-xs text-err">
          Éditeur verrouillé par un run : réessayez quand le verrou est libre.
        </p>
      ) : start.isError ? (
        <p role="alert" className="text-xs text-err">
          {start.error.message}
        </p>
      ) : null}
      {running ? <p className="text-xs text-ink-muted">Run {started?.mode ?? ''} en cours, en attente de l&apos;éditeur…</p> : null}
      {done && summary ? (
        <div className="text-xs">
          <p className="flex items-center gap-2">
            <StatusDot tone={summary.tone} />
            {started?.mode} · {summary.text}
          </p>
          {done.failures && done.failures.length > 0 ? (
            <ul className="mt-2 flex max-h-64 flex-col gap-1 overflow-auto font-mono">
              {done.failures.map((f) => (
                <li key={f.name}>
                  <span className="text-err">{f.name}</span> <span className="text-ink-soft">{f.message ?? ''}</span>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}
      <p className="mt-2 text-xs text-ink-faint">Entrer et sortir du Play Mode : non disponible (aucun pont côté éditeur).</p>
    </section>
  )
})
