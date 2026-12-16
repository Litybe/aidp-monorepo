import { useState } from 'react'
import { BUTTON, BUTTON_DANGER, BUTTON_PRIMARY, CARD, H2, INPUT, SELECT } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { PageHeader } from '../../components/ui/PageHeader'
import { showToast } from '../../lib/toast'
import { runInShell } from '../terminals/deskTerm'
import { BUMPS, devCommand, type Bump, type DevAction } from './devCommand'

const REPO_KEY = 'aidp-studio.dev.repo'
const TARGET_KEY = 'aidp-studio.dev.target'
const DEFAULT_REPO = 'D:\\AIDP'

const read = (key: string, fallback: string) => {
  try {
    return localStorage.getItem(key) ?? fallback
  } catch {
    return fallback
  }
}
const write = (key: string, value: string) => {
  try {
    localStorage.setItem(key, value)
  } catch {
    // Storage disabled: the value lasts for this page only.
  }
}

const TITLES: Record<DevAction, string> = { start: 'Dev : démarrer', stop: 'Dev : arrêter', status: 'Dev : statut', smoke: 'Dev : smoke test', release: 'Release' }

/** Desk only: each button opens a Desk terminal that runs scripts/dev.ps1 or scripts/release.ps1. No logic here. */
export default function DevPage() {
  const [repo, setRepo] = useState(() => read(REPO_KEY, DEFAULT_REPO))
  const [target, setTarget] = useState(() => read(TARGET_KEY, ''))
  const [bump, setBump] = useState<Bump>('patch')
  const [confirming, setConfirming] = useState(false)

  const run = (action: DevAction) => {
    const command = devCommand(repo, action, target, bump)
    if (!command) return showToast('Chemin du dépôt ou nom / chemin du worktree invalide.')
    write(REPO_KEY, repo.trim())
    write(TARGET_KEY, target.trim())
    setConfirming(false)
    runInShell(repo.trim(), TITLES[action], command).then(
      () => showToast('Terminal ouvert : voir la page Terminaux.'),
      (e: unknown) => showToast(e instanceof Error ? e.message : String(e)),
    )
  }
  const targetOk = devCommand(repo, 'status', target) !== null
  const repoOk = devCommand(repo, 'release', '') !== null

  return (
    <div className="flex flex-col gap-4">
      <PageHeader title="Dev" subtitle="Instance de développement isolée et publication d'une release, lancées dans un terminal du Desk." />
      <section className={CARD} aria-labelledby="dev-instance">
        <h2 id="dev-instance" className={H2}>
          <Icon name="terminal" size={14} /> Instance dev
        </h2>
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="flex flex-col gap-1 text-xs text-ink-muted">
            Dépôt AIDP (contient scripts/)
            <input className={INPUT} value={repo} onChange={(e) => setRepo(e.target.value)} spellCheck={false} />
          </label>
          <label className="flex flex-col gap-1 text-xs text-ink-muted">
            Nom ou chemin du worktree
            <input className={INPUT} value={target} onChange={(e) => setTarget(e.target.value)} placeholder="mon-test ou W:\wt\aidp-dev\mon-test" spellCheck={false} />
          </label>
        </div>
        <p className="mt-2 text-xs text-ink-faint">Un nom crée W:/wt/aidp-dev/NOM sur la branche dev/NOM. Daemon :3002, Studio :5174, CDP :9222.</p>
        <div className="mt-3 flex flex-wrap gap-2">
          <button type="button" className={`${BUTTON_PRIMARY} px-3 py-1 text-xs`} disabled={!targetOk || !repoOk} onClick={() => run('start')}>
            <Icon name="play" size={14} /> Démarrer l'instance dev
          </button>
          <button type="button" className={`${BUTTON} px-3 py-1 text-xs`} disabled={!targetOk || !repoOk} onClick={() => run('stop')}>
            Arrêter
          </button>
          <button type="button" className={`${BUTTON} px-3 py-1 text-xs`} disabled={!targetOk || !repoOk} onClick={() => run('status')}>
            Statut
          </button>
          <button type="button" className={`${BUTTON} px-3 py-1 text-xs`} disabled={!targetOk || !repoOk} onClick={() => run('smoke')}>
            Smoke test
          </button>
        </div>
      </section>
      <section className={CARD} aria-labelledby="dev-release">
        <h2 id="dev-release" className={H2}>
          <Icon name="bolt" size={14} /> Release
        </h2>
        <div className="flex flex-wrap items-center gap-2">
          <select aria-label="Type de version" className={`${SELECT} text-xs`} value={bump} onChange={(e) => setBump(e.target.value as Bump)}>
            {BUMPS.map((b) => (
              <option key={b.id} value={b.id}>
                {b.label}
              </option>
            ))}
          </select>
          {confirming ? (
            <>
              <span className="text-xs text-ink-muted">Publier une release {bump} sur GitHub ?</span>
              <button type="button" className={`${BUTTON_DANGER} px-3 py-1 text-xs`} onClick={() => run('release')}>
                Confirmer
              </button>
              <button type="button" className={`${BUTTON} px-3 py-1 text-xs`} onClick={() => setConfirming(false)}>
                Annuler
              </button>
            </>
          ) : (
            <button type="button" className={`${BUTTON} px-3 py-1 text-xs`} disabled={!repoOk} onClick={() => setConfirming(true)}>
              Publier une release
            </button>
          )}
        </div>
      </section>
    </div>
  )
}
