import { Button } from '../../components/ui/Button'
import { useState } from 'react'
import { apiPost } from '../../api/http'
import { routes, useApiAction } from '../../api/actions'
import type { RewindMode } from '../../api/generated/RewindMode'
import type { RewindResponse } from '../../api/generated/RewindResponse'
import type { SessionCheckpoint } from '../../api/generated/SessionCheckpoint'
import type { SessionCheckpointsResponse } from '../../api/generated/SessionCheckpointsResponse'
import { FeedbackLine } from '../../components/ActionControls'
import { Modal } from '../../components/run/Modal'

/** Asks what to restore before going back to a checkpoint. */
export function RewindModal({
  sessionId,
  checkpoint,
  info,
  onClose,
  onDone,
}: {
  sessionId: string
  checkpoint: SessionCheckpoint
  info: SessionCheckpointsResponse
  onClose: () => void
  onDone: (res: RewindResponse) => void
}) {
  const [mode, setMode] = useState<RewindMode>('code_only')
  const rewind = useApiAction((selected: RewindMode) =>
    apiPost<RewindResponse>(routes.sessionRewind(sessionId), { turn: checkpoint.turn, mode: selected }).then(onDone),
  )
  return (
    <Modal title={`Rembobiner au tour ${checkpoint.turn}`} onClose={onClose}>
      <div className="space-y-3 text-sm text-ink">
        <p className="text-xs text-ink-muted">
          Checkpoint <code className="font-mono text-ink">{checkpoint.sha.slice(0, 7)}</code> — {checkpoint.label}
        </p>
        <fieldset className="space-y-2">
          <legend className="text-xs font-medium text-ink-muted">Portée du rewind</legend>
          <label className="flex min-h-11 cursor-pointer items-start gap-2 rounded-sm border border-line bg-canvas p-2">
            <input type="radio" name="rewindMode" checked={mode === 'code_only'} onChange={() => setMode('code_only')} className="mt-1" />
            <span>
              <span className="block font-medium">Code seul</span>
              <span className="block text-xs text-ink-faint">Restaure les fichiers du worktree sans modifier la conversation.</span>
            </span>
          </label>
          <label
            className={`flex min-h-11 items-start gap-2 rounded-sm border border-line bg-canvas p-2 ${info.providerSupportsConversationRewind ? 'cursor-pointer' : 'cursor-not-allowed opacity-60'}`}
            title={info.providerSupportsConversationRewind ? undefined : 'Ce fournisseur ne supporte pas le retour conversationnel à un tour antérieur.'}
          >
            <input
              type="radio"
              name="rewindMode"
              disabled={!info.providerSupportsConversationRewind}
              checked={mode === 'code_and_conversation'}
              onChange={() => setMode('code_and_conversation')}
              className="mt-1"
            />
            <span>
              <span className="block font-medium">Code + conversation</span>
              <span className="block text-xs text-ink-faint">
                {info.providerSupportsConversationRewind
                  ? 'Restaure le worktree et ouvre une session Claude reprise (--resume, historique complet conservé).'
                  : 'Conversation non rembobinée : ce fournisseur ne supporte pas la reprise à un tour.'}
              </span>
            </span>
          </label>
        </fieldset>
        {!info.canRewind && info.blockedReason ? (
          <p className="rounded-sm border border-err/50 bg-err/10 p-2 text-xs text-err" role="alert">
            {info.blockedReason}
          </p>
        ) : null}
        <FeedbackLine feedback={rewind.feedback} />
        <div className="flex justify-end gap-2">
          <Button className="min-h-11" onClick={onClose}>
            Annuler
          </Button>
          <Button
            variant="primary"
            className="min-h-11"
            disabled={!info.canRewind || rewind.feedback.pending}
            onClick={() => rewind.run(mode)}
          >
            {rewind.feedback.pending ? 'Restauration…' : 'Rembobiner le worktree'}
          </Button>
        </div>
      </div>
    </Modal>
  )
}
