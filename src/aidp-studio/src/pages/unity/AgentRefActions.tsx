import { lazy, Suspense, useState } from 'react'
import { useCurrentProject } from '../../components/ProjectSelector'
import { BUTTON } from '../../components/ui/classes'
import { showToast } from '../../lib/toast'

const NewConversationDialog = lazy(() => import('../sessions/NewConversationDialog'))

export interface AgentRef {
  /** Asset path, `Assets/...`. */
  path: string
  guid?: string | null | undefined
  /** The alert or what is known of the asset, one line. */
  detail?: string | undefined
  /** The `aidp unity ...` command that reproduces the diagnostic. */
  command: string
}

/** The `aidp unity deps` command of an asset. */
export const depsCommand = (path: string) => `aidp unity deps --project . --path ${path}`

/** The compact markdown block an agent receives: `@path`, GUID, diagnostic, command. */
export function refMarkdown(ref: AgentRef): string {
  const lines = [`@${ref.path}`]
  if (ref.guid) lines.push(`- GUID: ${ref.guid}`)
  if (ref.detail) lines.push(`- Diagnostic: ${ref.detail}`)
  lines.push(`- Commande: \`${ref.command}\``)
  return lines.join('\n')
}

/** `Copier ref @` and `Agent`: hand an asset or an alert to an agent. */
export function AgentRefActions({ reference }: { reference: AgentRef }) {
  const project = useCurrentProject()
  const [open, setOpen] = useState(false)
  const markdown = refMarkdown(reference)
  const copy = () => {
    navigator.clipboard.writeText(markdown).then(
      () => showToast('Référence copiée'),
      () => showToast('Copie impossible'),
    )
  }
  return (
    <span className="inline-flex gap-1">
      <button type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} onClick={copy}>
        Copier ref @
      </button>
      <button type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} onClick={() => setOpen(true)}>
        Agent
      </button>
      {open ? (
        <Suspense fallback={null}>
          <NewConversationDialog
            onClose={() => setOpen(false)}
            initialProjectId={project ?? undefined}
            initialPrompt={`Analyse cette référence Unity et corrige le problème si c'est justifié :\n\n${markdown}`}
          />
        </Suspense>
      ) : null}
    </span>
  )
}
