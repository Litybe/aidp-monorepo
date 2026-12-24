import { Button } from '../../components/ui/Button'
import { useNavigate } from '@tanstack/react-router'
import { useRef } from 'react'
import { apiPost } from '../../api/http'
import { routes, useApiAction } from '../../api/actions'
import { useLaunchDefaults, useRefreshModels, useSessionCommands } from '../../api/f1queries'
import { FeedbackLine } from '../../components/ActionControls'
import { ModelEffortPicker } from './ModelEffortPicker'
import { canReply, isFinal } from './sessionState'
import { useIsMobile } from '../../lib/media'
import { showToast } from '../../lib/toast'
import { Composer } from './Composer'
import { filePayload, imagePayload, isImageFile, textWithFiles, textWithLinks } from './composerFiles'
import type { ComposerMessage, Pending } from './composerFiles'

/** How long a sent message stays shown before the daemon echoes it; after that it is dropped. */
const PENDING_GRACE_MS = 15_000


/** Why the reply box is locked. */
function placeholderOf(status: string): string {
  if (status === 'starting') return 'Session en démarrage…'
  if (status === 'cancelling') return 'Annulation en cours…'
  return isFinal(status) ? 'Session terminée' : 'Session en attente'
}

/** The message bar of a session: its model and effort, `/compact`, and replies with their attachments. */
export function SessionComposer({ sessionId, status, locked, fixedModel, agent, model, effort, busy, onStop, onSwitchSession, onPending, onSettled }: { sessionId: string; status: string; locked: boolean; fixedModel: boolean; agent: string; model: string | null; effort: string | null; busy: boolean; onStop: () => void; onSwitchSession?: ((nextId: string) => void) | undefined; onPending: (entry: Omit<Pending, 'base'>) => void; onSettled: (id: number) => void }) {
  const navigate = useNavigate()
  const replyable = canReply(status) && !locked
  const mobile = useIsMobile()
  const commands = useSessionCommands(sessionId).data
  const canCompact = Boolean(commands?.some((c) => c.kind === 'command' && c.name === 'compact'))
  const reply = useApiAction((body: { text: string }) => apiPost(routes.sessionReply(sessionId), body))
  // `agent` is the display name (`Hermes`); the daemon matches provider ids exactly (`hermes`).
  const defaults = useLaunchDefaults(agent.toLowerCase()).data
  const refreshModels = useRefreshModels(agent.toLowerCase())
  const modelChoices = defaults?.models ?? []
  const currentChoice = modelChoices.find((choice) => choice.id === model)
  const effortChoices = currentChoice?.efforts ?? modelChoices[0]?.efforts ?? []
  const wantedEffort = effort ?? currentChoice?.defaultEffort ?? ''
  const shownEffort = effortChoices.includes(wantedEffort) ? wantedEffort : ''
  const changeModel = (patch: { model?: string; effort?: string }) => {
    apiPost<{ sessionId?: string }>(routes.sessionModel(sessionId), patch)
      .then((res) => {
        if (res.sessionId && res.sessionId !== sessionId) {
          if (onSwitchSession) onSwitchSession(res.sessionId)
          else return navigate({ to: '/sessions/$id', params: { id: res.sessionId } })
        }
      })
      .catch((error: unknown) => showToast(`Changement de modèle impossible : ${error instanceof Error ? error.message : String(error)}`))
  }
  const nextId = useRef(1)
  const send = async ({ text, files, links }: ComposerMessage) => {
    const images = files.filter((item) => isImageFile(item.file))
    const others = files.filter((item) => !isImageFile(item.file))
    const id = nextId.current++
    // Shown at once; the daemon's own `user_message` replaces it.
    onPending({ id, text: textWithLinks(textWithFiles(text, others.map((item) => `📎 ${item.file.name}`)), links), images: images.flatMap((item) => (item.preview ? [item.preview] : [])) })
    try {
      const paths: string[] = []
      for (const item of others) {
        const saved = await apiPost<{ path: string }>(routes.sessionUpload(sessionId), await filePayload(item))
        paths.push(saved.path)
      }
      const attachments = await Promise.all(images.map(imagePayload))
      await apiPost(routes.sessionReply(sessionId), { text: textWithLinks(textWithFiles(text, paths), links), ...(attachments.length ? { attachments } : {}) })
      window.setTimeout(() => onSettled(id), PENDING_GRACE_MS)
    } catch (error) {
      onSettled(id)
      showToast(`Envoi impossible : ${error instanceof Error ? error.message : String(error)}`)
      throw error
    }
  }
  const writePlaceholder = busy ? (mobile ? 'Ajouter une consigne…' : 'Ajouter une consigne : elle sera mise en file d’attente') : mobile ? 'Écrire un message…' : 'Écrire un message, / pour les commandes'
  return (
    <>
      <Composer
        draftKey={sessionId}
        label={`Message à ${agent}`}
        placeholder={replyable ? writePlaceholder : locked && canReply(status) ? 'Prends la main pour écrire à l’agent' : placeholderOf(status)}
        disabled={!replyable}
        commands={commands}
        filesOwner={`/sessions/${encodeURIComponent(sessionId)}`}
        busy={busy}
        onStop={onStop}
        onSend={send}
        controls={
          defaults ? (
              <div className="min-w-0 max-md:mr-auto">
              <ModelEffortPicker
                choices={modelChoices}
                modelId={currentChoice ? currentChoice.id : null}
                fallbackLabel={model ?? 'Modèle par défaut'}
                efforts={effortChoices}
                effort={shownEffort}
                disabled={!replyable || fixedModel}
                onChangeModel={(id) => changeModel({ model: id })}
                onChangeEffort={(level) => changeModel({ effort: level })}
                onRefresh={() => refreshModels.mutate()}
                refreshing={refreshModels.isPending}
              />
              </div>
          ) : null
        }
        footer={
          <div className={`flex flex-wrap items-center gap-1 border-t border-line px-2 py-1 ${mobile && !(replyable && canCompact) && !(model && !currentChoice) ? 'hidden' : ''}`}>
            <span className="flex min-w-0 items-center gap-2 px-1 text-xs text-ink-muted">
              {model && !currentChoice ? <span className="truncate">{model}</span> : null}
            </span>
            {replyable && canCompact ? (
              <Button
                size="xs" className="font-mono pointer-coarse:h-11"
                title="Compacter le contexte de la session"
                disabled={reply.feedback.pending}
                onClick={() => reply.run({ text: '/compact' })}
              >
                /compact
              </Button>
            ) : null}
            <span className="ml-auto flex items-center gap-3 pr-2 text-[11px] text-ink-faint @max-[56rem]:hidden pointer-coarse:hidden">
              <span><kbd>⏎</kbd> envoyer</span>
              <span><kbd>⇧⏎</kbd> ligne</span>
              <span><kbd>/</kbd> commandes</span>
              <span><kbd>@</kbd> fichiers</span>
            </span>
          </div>
        }
      />
      <FeedbackLine feedback={reply.feedback} />
    </>
  )
}
