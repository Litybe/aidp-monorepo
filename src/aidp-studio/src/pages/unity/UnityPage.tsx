import { PageHeader } from '../../components/ui/PageHeader'
import { CARD, H2 } from '../../components/ui/classes'
import { useSearch } from '@tanstack/react-router'
import { memo, useState } from 'react'
import { Async } from '../../components/Async'
import { StatusDot } from '../../components/StatusDot'
import { formatDateTime, formatDurationMs } from '../../lib/format'
import type { CompileResult, UnityStatus } from '../../api/types/unity'
import { TestQueueCard } from './TestQueueCard'
import { PlaytestCapturesCard } from './PlaytestCapturesCard'
import { UnityConsoleCard } from './UnityConsoleCard'
import { UnityTestRunCard } from './UnityTestRunCard'
import { UnityAnimTab } from './UnityAnimTab'
import { UnityAnimatorTab } from './UnityAnimatorTab'
import { UnityDataTab } from './UnityDataTab'
import { UnityScenesTab } from './UnityScenesTab'
import { UnityAudioTab } from './UnityAudioTab'
import { UnityBuildTab } from './UnityBuildTab'
import { UnityPaletteTab } from './UnityPaletteTab'
import { UnityHealthTab } from './UnityHealthTab'
import { UnityLightLabTab } from './UnityLightLabTab'
import { UnityPrefabsTab } from './UnityPrefabsTab'
import { ticketLabel, useReleaseLock, useUnityStatus } from './queries'


const EditorCard = memo(function EditorCard({ editor }: { editor: UnityStatus['editor'] }) {
  return (
    <section className={CARD} aria-label="Éditeur">
      <h2 className={H2}>Éditeur</h2>
      <p className="flex items-center gap-2">
        <StatusDot tone={editor.running ? 'ok' : 'muted'} />
        {editor.running ? 'ouvert' : 'fermé'}
        {editor.pid !== null && editor.running ? <span className="text-ink-muted">PID {editor.pid}</span> : null}
      </p>
      <p className="mt-1 break-all text-xs text-ink-muted">{editor.projectPath ?? 'projet inconnu'}</p>
    </section>
  )
})

function ReleaseButton() {
  const release = useReleaseLock()
  const [confirming, setConfirming] = useState(false)
  if (!confirming) {
    return (
      <button type="button" className="rounded border border-line-strong px-2 py-1 text-xs hover:bg-raised" onClick={() => setConfirming(true)}>
        Libérer
      </button>
    )
  }
  return (
    <span className="flex flex-wrap items-center gap-2 text-xs">
      <span className="text-accent">Libérer le verrou ? L&apos;étape en cours perd l&apos;éditeur.</span>
      <button
        type="button"
        className="rounded-sm border border-err/50 bg-err/10 px-2.5 py-1 font-medium text-err hover:bg-err/20 disabled:opacity-40"
        disabled={release.isPending}
        onClick={() => release.mutate(undefined, { onSettled: () => setConfirming(false) })}
      >
        Confirmer la libération
      </button>
      <button type="button" className="rounded border border-line-strong px-2 py-1 hover:bg-raised" onClick={() => setConfirming(false)}>
        Annuler
      </button>
      {release.isError ? (
        <span role="alert" className="text-err">
          {release.error.message}
        </span>
      ) : null}
    </span>
  )
}

const LockCard = memo(function LockCard({ lock }: { lock: UnityStatus['lock'] }) {
  return (
    <section className={CARD} aria-label="Verrou unity-editor">
      <h2 className={H2}>Verrou unity-editor</h2>
      {lock.held ? (
        <div className="flex flex-col gap-2">
          {lock.holder ? (
            <dl className="grid grid-cols-[6rem_1fr] gap-y-0.5">
              <dt className="text-ink-muted">Détenteur</dt>
              <dd>
                {ticketLabel(lock.holder.ticketKey)} <span className="text-ink-faint">({lock.holder.flowKey})</span>
              </dd>
              <dt className="text-ink-muted">Étape</dt>
              <dd>{lock.holder.stepId}</dd>
              <dt className="text-ink-muted">Depuis</dt>
              <dd>{formatDateTime(lock.holder.since)}</dd>
            </dl>
          ) : (
            <p className="text-ink-soft">Verrou pris, détenteur inconnu.</p>
          )}
          <div>
            <ReleaseButton />
          </div>
        </div>
      ) : (
        <p className="text-ink-muted">Libre.</p>
      )}
    </section>
  )
})

const CompileCard = memo(function CompileCard({ compile }: { compile: CompileResult | null }) {
  return (
    <section className={CARD} aria-label="Dernière compile gate">
      <h2 className={H2}>Dernière compile gate</h2>
      {compile ? (
        <>
          <p className="flex items-center gap-2">
            <StatusDot tone={compile.ok ? 'ok' : 'danger'} />
            {compile.ok ? 'réussie' : `${compile.errors.length} erreur${compile.errors.length > 1 ? 's' : ''}`}
            <span className="text-xs text-ink-muted">
              {compile.warnings} avertissement{compile.warnings > 1 ? 's' : ''} · {formatDurationMs(compile.durationMs)} ·{' '}
              {formatDateTime(compile.finishedAt)}
            </span>
          </p>
          {compile.errors.length > 0 ? (
            <ul className="mt-2 flex max-h-64 flex-col gap-1 overflow-auto font-mono text-xs">
              {compile.errors.map((error) => (
                <li key={`${error.file}:${error.line}:${error.message}`}>
                  <span className="text-err">
                    {error.file}:{error.line}
                  </span>{' '}
                  <span className="text-ink-soft">{error.message}</span>
                </li>
              ))}
            </ul>
          ) : null}
        </>
      ) : (
        <p className="text-ink-muted">Aucune compile enregistrée.</p>
      )}
    </section>
  )
})

const PlaytestCard = memo(function PlaytestCard({ playtest }: { playtest: UnityStatus['lastPlaytest'] }) {
  return (
    <section className={CARD} aria-label="Dernier playtest">
      <h2 className={H2}>Dernier playtest</h2>
      {playtest ? (
        <p className="flex items-center gap-2">
          <StatusDot tone={playtest.passed ? 'ok' : 'danger'} />
          {playtest.passed ? 'réussi' : 'échoué'}
          <span className="text-xs text-ink-muted">
            {playtest.id} · {formatDateTime(playtest.finishedAt)}
          </span>
        </p>
      ) : (
        <p className="text-ink-muted">Aucun playtest enregistré.</p>
      )}
    </section>
  )
})

/** Editor, lock, compile, playtest, console, tests and captures (also a chat card). */
export function UnityOpsTab() {
  const query = useUnityStatus()
  return (
    <section className="flex max-w-3xl flex-col gap-4">
      <Async query={query} what="État de l'éditeur Unity">
        {(status) => (
          <>
            <EditorCard editor={status.editor} />
            <LockCard lock={status.lock} />
            <CompileCard compile={status.lastCompile} />
            <PlaytestCard playtest={status.lastPlaytest} />
          </>
        )}
      </Async>
      <UnityConsoleCard />
      <TestQueueCard />
      <UnityTestRunCard />
      <PlaytestCapturesCard />
    </section>
  )
}

const TABS = [
  { id: 'ops', label: 'Ops' },
  { id: 'health', label: 'Health' },
  { id: 'prefabs', label: 'Prefabs' },
  { id: 'light', label: 'Light Lab' },
  { id: 'anim', label: 'Anim' },
  { id: 'animator', label: 'Animator' },
  { id: 'data', label: 'Data' },
  { id: 'scenes', label: 'Scenes' },
  { id: 'palette', label: 'Palette' },
  { id: 'build', label: 'Build' },
  { id: 'audio', label: 'Audio' },
] as const
type TabId = (typeof TABS)[number]['id']

const isTab = (value: unknown): value is TabId => TABS.some((t) => t.id === value)
const text = (value: unknown): string | null => (typeof value === 'string' && value ? value : null)

/** `/unity?tab=prefabs&path=Assets/…` (or `&script=` for Data) opens a tab on one asset, as a chat card links it. */
export default function UnityPage() {
  const search = useSearch({ strict: false }) as { tab?: unknown; path?: unknown; script?: unknown }
  const [tab, setTab] = useState<TabId>(isTab(search.tab) ? search.tab : 'ops')
  const initial = text(search.path)
  return (
    <section className="@container flex flex-col gap-4">
      <PageHeader title="Unity" />
      <div role="tablist" aria-label="Outils Unity" className="flex gap-1 overflow-x-auto whitespace-nowrap border-b border-line">
        {TABS.map(({ id, label }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            className="-mb-px border-b-2 border-transparent px-3 py-1.5 text-sm text-ink-muted hover:text-ink aria-selected:border-accent aria-selected:text-ink"
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>
      {tab === 'ops' ? <UnityOpsTab /> : null}
      {tab === 'health' ? <UnityHealthTab /> : null}
      {tab === 'prefabs' ? <UnityPrefabsTab key={initial} initial={initial} /> : null}
      {tab === 'light' ? <UnityLightLabTab key={initial} initial={initial} /> : null}
      {tab === 'anim' ? <UnityAnimTab key={initial} initial={initial} /> : null}
      {tab === 'animator' ? <UnityAnimatorTab key={initial} initial={initial} /> : null}
      {tab === 'data' ? <UnityDataTab key={text(search.script)} initial={text(search.script)} /> : null}
      {tab === 'scenes' ? <UnityScenesTab /> : null}
      {tab === 'palette' ? <UnityPaletteTab /> : null}
      {tab === 'build' ? <UnityBuildTab /> : null}
      {tab === 'audio' ? <UnityAudioTab key={initial} initial={initial} /> : null}
    </section>
  )
}
