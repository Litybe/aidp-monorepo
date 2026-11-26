import { useMutation } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { apiSend } from '../../api/send'
import type { SessionInfo } from '../../api/types'
import { Modal } from '../../components/run/Modal'
import { BUTTON, BUTTON_PRIMARY, INPUT } from '../../components/ui/classes'
import { showToast } from '../../lib/toast'

/** Body of `POST /api/sessions`: a free session (engine `prompt`); `origin ui` keeps the process alive between turns. */
export function startBody(projectId: string, prompt: string) {
  return { projectId, prompt: prompt.trim(), origin: { kind: 'ui' } }
}

/** « Nouvelle session »: a prompt on the project picked in the top bar; opens the session it starts. */
export default function NewSessionDialog({ projectId, projectName, onClose }: { projectId: string; projectName: string; onClose: () => void }) {
  const navigate = useNavigate()
  const [prompt, setPrompt] = useState('')
  const start = useMutation({
    retry: false,
    mutationFn: (text: string) => apiSend<SessionInfo>('POST', '/sessions', startBody(projectId, text)),
    onSuccess: (reply) => {
      onClose()
      // A busy project queues the launch: the answer is a queue entry, not a session yet.
      if (reply.status === 'queued') showToast('Projet occupé : la session démarrera à son tour.')
      else void navigate({ to: '/sessions/$id', params: { id: reply.id } })
    },
  })
  return (
    <Modal title="Nouvelle session" onClose={onClose}>
      <form
        className="space-y-3"
        onSubmit={(event) => {
          event.preventDefault()
          if (prompt.trim() !== '') start.mutate(prompt)
        }}
      >
        <p className="text-xs text-ink-muted">
          Projet : <span className="font-medium text-ink">{projectName}</span>
        </p>
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Message</span>
          <textarea className={`${INPUT} min-h-28 w-full`} rows={5} required value={prompt} onChange={(event) => setPrompt(event.target.value)} />
        </label>
        {start.error ? (
          <p className="rounded-md border border-rose-900/60 bg-rose-950/30 p-2 text-xs text-rose-300" role="alert">
            {start.error.message}
          </p>
        ) : null}
        <div className="flex justify-end gap-2">
          <button type="button" className={`${BUTTON} min-h-11`} onClick={onClose}>
            Annuler
          </button>
          <button type="submit" className={`${BUTTON_PRIMARY} min-h-11`} disabled={start.isPending || prompt.trim() === ''}>
            {start.isPending ? 'Envoi…' : 'Démarrer'}
          </button>
        </div>
      </form>
    </Modal>
  )
}
