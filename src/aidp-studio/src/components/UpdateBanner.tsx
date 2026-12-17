import { useInstallUpdate, useRetryUpdateDownload, useUpdateStatus } from '../api/update'
import { BUTTON, BUTTON_PRIMARY } from './ui/classes'

const CONFIRM_NOW = 'Installer maintenant coupe les runs en cours. Continuer ?'

/** Bandeau de mise à jour : tout l'état vient du daemon (`GET /api/update`), le front n'affiche que cela. */
export function UpdateBanner() {
  const { data } = useUpdateStatus()
  const install = useInstallUpdate()
  const retry = useRetryUpdateDownload()
  if (!data) return null
  const version = data.latest ?? ''
  let message: string
  switch (data.state) {
    case 'downloading':
      if (!data.available) return null
      message = `Nouvelle version ${version} · téléchargement…`
      break
    case 'downloaded':
      message = `Nouvelle version ${version} prête`
      break
    case 'pending':
      message =
        data.pendingWhen === 'now'
          ? `Installation de ${version} en cours…`
          : `Installation de ${version} dès que AIDP est inactif`
      break
    case 'applying':
      message = `Installation de ${version} en cours : AIDP va redémarrer`
      break
    case 'error':
      message = `Mise à jour impossible : ${data.error ?? 'erreur inconnue'}`
      break
    default:
      if (!data.available) return null
      message = `Nouvelle version ${version} disponible`
  }
  const failure = install.error ?? retry.error
  return (
    <div role="status" data-testid="update-banner" className="flex flex-wrap items-center gap-2 border-b border-line bg-accent-soft px-3 py-1.5 text-[13px] text-ink">
      <span className={data.state === 'error' ? 'text-err' : ''}>{message}</span>
      {failure ? <span className="text-err">{failure.message}</span> : null}
      {data.state === 'downloaded' ? (
        <span className="ml-auto flex flex-wrap gap-2">
          <button type="button" className={BUTTON_PRIMARY} disabled={install.isPending} onClick={() => install.mutate('idle')}>
            Installer au repos
          </button>
          <button
            type="button"
            className={BUTTON}
            disabled={install.isPending}
            onClick={() => {
              if (window.confirm(CONFIRM_NOW)) install.mutate('now')
            }}
          >
            Installer maintenant
          </button>
        </span>
      ) : null}
      {data.state === 'error' ? (
        <button type="button" className={`${BUTTON} ml-auto`} disabled={retry.isPending} onClick={() => retry.mutate()}>
          Réessayer
        </button>
      ) : null}
    </div>
  )
}
