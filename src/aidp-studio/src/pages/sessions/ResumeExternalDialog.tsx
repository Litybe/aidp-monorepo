import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import type { ExternalSession } from '../../api/f1queries'
import { queryKeys } from '../../api/queries'
import { apiSend } from '../../api/send'
import { DictationButton } from '../../components/DictationButton'
import { appendText } from '../../components/useDictation'
import { Modal } from '../../components/run/Modal'
import { BUTTON, BUTTON_PRIMARY, INPUT } from '../../components/ui/classes'

interface Launched {
  id: string
  status: string
}

/** Continues a session started on the PC from the phone: a message, then the chat page. */
export default function ResumeExternalDialog({ session, projectId, onClose }: { session: ExternalSession; projectId: string; onClose: () => void }) {
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const [prompt, setPrompt] = useState('')
  const [queued, setQueued] = useState(false)
  const resume = useMutation({
    retry: false,
    mutationFn: () =>
      apiSend<Launched>('POST', '/sessions', {
        projectId,
        prompt: prompt.trim(),
        resumeFrom: session.id,
        external: true,
        origin: { kind: 'studio-chat' },
        autoClose: false,
      }),
    onSuccess: (launched) => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.sessions })
      if (launched.status === 'queued') setQueued(true)
      else void navigate({ to: '/sessions/$id', params: { id: launched.id } })
    },
  })
  if (queued)
    return (
      <Modal title="Reprendre la session" onClose={onClose}>
        <p className="text-sm text-ink">Projet occupé : la reprise est en file d'attente.</p>
        <button type="button" className={`${BUTTON} mt-3 min-h-11`} onClick={onClose}>
          Fermer
        </button>
      </Modal>
    )
  return (
    <Modal title="Reprendre la session" onClose={onClose}>
      <form
        className="space-y-3"
        onSubmit={(event) => {
          event.preventDefault()
          resume.mutate()
        }}
      >
        <p className="line-clamp-3 text-xs text-ink-muted">{session.firstPrompt || session.id}</p>
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Message</span>
          <span className="flex flex-wrap items-start gap-2">
            <textarea
              className={`${INPUT} min-h-32 min-w-0 flex-1`}
              rows={6}
              value={prompt}
              onChange={(event) => setPrompt(event.target.value)}
              onFocus={(event) => {
                const field = event.currentTarget
                window.setTimeout(() => field.scrollIntoView({ block: 'center', behavior: 'smooth' }), 300)
              }}
            />
            <DictationButton onAppend={(text) => setPrompt((value) => appendText(value, text))} />
          </span>
        </label>
        {resume.error ? (
          <p className="rounded-md border border-rose-900/60 bg-rose-950/30 p-2 text-xs text-rose-300" role="alert">
            {resume.error.message}
          </p>
        ) : null}
        <div className="sticky bottom-0 z-10 -mx-4 -mb-4 flex justify-end gap-2 rounded-b-card border-t border-line bg-card p-3">
          <button type="button" className={`${BUTTON} min-h-11`} onClick={onClose}>
            Annuler
          </button>
          <button type="submit" className={`${BUTTON_PRIMARY} min-h-11`} disabled={resume.isPending || !prompt.trim()}>
            {resume.isPending ? 'Reprise…' : 'Reprendre'}
          </button>
        </div>
      </form>
    </Modal>
  )
}
