import { useEffect, useState, useSyncExternalStore } from 'react'
import { useProviders } from '../../api/f1queries'
import { useProjects } from '../../api/queries'
import { useDaemonTerminals } from '../../api/terminals'
import { useCurrentProject } from '../../components/ProjectSelector'
import { BUTTON, BUTTON_PRIMARY, SELECT } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { PageHeader } from '../../components/ui/PageHeader'
import { openInNewWindow } from '../../desk/native'
import { showToast } from '../../lib/toast'
import { DeskTerminal } from './DeskTerminal'
import { closeTab, getFrame, getState, LAYOUT_COUNT, openSession, openShell, pinRemote, setActive, setLayout, subscribeFrame, subscribeState, termAvailable, visibleTabs, type DeskTab, type Layout } from './deskTerm'

const LAYOUTS: { id: Layout; label: string }[] = [
  { id: 'one', label: '1' },
  { id: 'two', label: '2' },
  { id: 'grid', label: '4' },
]
const GRID: Record<Layout, string> = { one: 'grid-cols-1', two: 'grid-cols-2', grid: 'grid-cols-2 grid-rows-2' }

function useTabFrame(id: number) {
  return useSyncExternalStore(subscribeFrame(id), () => getFrame(id))
}

function TabButton({ tab, active }: { tab: DeskTab; active: boolean }) {
  const frame = useTabFrame(tab.id)
  return (
    <span className={`flex items-center gap-1 rounded-sm border px-2 py-1 text-xs ${active ? 'border-accent-strong bg-accent-soft text-ink' : 'border-line bg-card text-ink-muted'}`}>
      <button type="button" className="max-w-48 truncate" onClick={() => setActive(tab.id)} title={tab.cwd}>
        <Icon name={tab.kind === 'shell' ? 'terminal' : 'sparkles'} size={12} className="mr-1 inline" />
        {frame?.title || tab.title}
        {frame?.dead ? ' (terminé)' : ''}
      </button>
      {tab.remoteId ? (
        <button
          type="button"
          aria-label={`Ouvrir ${tab.title} dans une nouvelle fenêtre`}
          title="Ouvrir dans une nouvelle fenêtre"
          onClick={() => {
            const remoteId = tab.remoteId as string
            void closeTab(tab.id, false).then(() => openInNewWindow(`/terminals?attach=${encodeURIComponent(remoteId)}`))
          }}
        >
          <Icon name="external" size={12} />
        </button>
      ) : null}
      <button
        type="button"
        aria-label={tab.kind === 'shell' ? `Fermer ${tab.title}` : `Détacher ${tab.title} (la session continue)`}
        title={tab.kind === 'shell' ? 'Fermer le shell' : 'Détacher (la session continue)'}
        onClick={() => void closeTab(tab.id, false)}
      >
        <Icon name="x" size={12} />
      </button>
    </span>
  )
}

export default function TerminalsPage() {
  const { tabs, active, layout } = useSyncExternalStore(subscribeState, getState)
  const projects = useProjects().data ?? []
  const projectId = useCurrentProject()
  const cwd = projects.find((p) => p.id === projectId)?.path ?? ''
  const daemon = useDaemonTerminals().data ?? []
  const attachable = daemon.filter((t) => t.alive && !tabs.some((tab) => tab.remoteId === t.id))
  const shown = visibleTabs(tabs, active, layout)
  const pickable = (useProviders().data?.providers ?? []).filter((p) => p.found && p.sessionPickable)
  const [providerId, setProviderId] = useState('')
  const provider = pickable.some((p) => p.id === providerId) ? providerId : (pickable.find((p) => p.id === 'claude') ?? pickable[0])?.id ?? ''
  // A window opened by « Ouvrir dans une nouvelle fenêtre » follows the terminal named in `?attach=`.
  useEffect(() => {
    const id = new URLSearchParams(window.location.search).get('attach')
    if (id && termAvailable()) void pinRemote(id, 'Session', '')
  }, [])

  if (!termAvailable()) {
    return <EmptyState icon="terminal" title="Terminaux disponibles dans AIDP Desk uniquement." hint="Le terminal de session reste accessible depuis la page Sessions." />
  }
  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <PageHeader title="Terminaux" subtitle={cwd ? `Nouveau shell dans ${cwd}` : 'Aucun projet : le shell démarre dans le dossier courant'}>
        <div role="group" aria-label="Disposition" className="flex gap-1">
          {LAYOUTS.map((l) => (
            <button key={l.id} type="button" aria-pressed={layout === l.id} className={`${BUTTON} px-2 py-1 text-xs aria-pressed:border-accent-strong aria-pressed:text-ink`} onClick={() => setLayout(l.id)}>
              {l.label}
            </button>
          ))}
        </div>
        {attachable.length > 0 ? (
          <select
            aria-label="Attacher une session"
            className={`${SELECT} text-xs`}
            value=""
            onChange={(e) => {
              const t = attachable.find((x) => x.id === e.target.value)
              if (t) void pinRemote(t.id, t.title, t.cwd)
            }}
          >
            <option value="">Attacher une session…</option>
            {attachable.map((t) => (
              <option key={t.id} value={t.id}>
                {t.title}
              </option>
            ))}
          </select>
        ) : null}
        <button type="button" className={`${BUTTON_PRIMARY} px-3 py-1 text-xs`} onClick={() => void openShell(cwd)}>
          <Icon name="plus" size={14} /> Nouveau shell
        </button>
        {pickable.length > 0 ? (
          <span className="flex gap-1">
            <select aria-label="Fournisseur de la session" className={`${SELECT} text-xs`} value={provider} onChange={(e) => setProviderId(e.target.value)}>
              {pickable.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.id}
                </option>
              ))}
            </select>
            <button type="button" className={`${BUTTON} px-3 py-1 text-xs`} onClick={() => void openSession({ cwd, title: provider, kind: 'claude', provider }, provider).catch((e: unknown) => showToast(e instanceof Error ? e.message : String(e)))}>
              <Icon name="sparkles" size={14} /> Nouvelle session agent
            </button>
          </span>
        ) : null}
      </PageHeader>
      {tabs.length === 0 ? (
        <EmptyState icon="terminal" title="Aucun terminal ouvert." hint="Ouvrez un shell ou attachez une session agent." />
      ) : (
        <>
          <div className="flex shrink-0 flex-wrap gap-1.5">
            {tabs.map((tab) => (
              <TabButton key={tab.id} tab={tab} active={tab.id === active} />
            ))}
          </div>
          <div className={`grid min-h-0 flex-1 gap-2 ${GRID[layout]}`}>
            {shown.map((tab) => (
              <div key={tab.id} className={`min-h-0 min-w-0 rounded border p-1 ${tab.id === active ? 'border-accent-strong' : 'border-line'}`} onMouseDown={() => setActive(tab.id)}>
                <DeskTerminal id={tab.id} active={tab.id === active} />
              </div>
            ))}
            {shown.length < LAYOUT_COUNT[layout] && layout !== 'one'
              ? Array.from({ length: LAYOUT_COUNT[layout] - shown.length }, (_, i) => <div key={`empty-${i}`} className="rounded border border-dashed border-line" />)
              : null}
          </div>
        </>
      )}
    </div>
  )
}
