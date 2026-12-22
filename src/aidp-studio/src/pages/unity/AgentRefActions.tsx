import { useNavigate } from '@tanstack/react-router'
import { useScopedProject } from '../../components/ProjectSelector'
import { BUTTON } from '../../components/ui/classes'
import { showToast } from '../../lib/toast'
import { NEW_SESSION_DRAFT } from '../sessions/newSession'
import { queueComposerDraft } from './unityConsole'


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
  const project = useScopedProject()
  const navigate = useNavigate()
  const markdown = refMarkdown(reference)
  const copy = () => {
    navigator.clipboard.writeText(markdown).then(
      () => showToast('Référence copiée'),
      () => showToast('Copie impossible'),
    )
  }
  const ask = () => {
    queueComposerDraft(NEW_SESSION_DRAFT, `Analyse cette référence Unity et corrige le problème si c'est justifié :\n\n${markdown}`)
    void navigate({ to: '/sessions/new', search: project ? { project } : {} })
  }
  return (
    <span className="inline-flex gap-1">
      <button type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} onClick={copy}>
        Copier ref @
      </button>
      <button type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} onClick={ask}>
        Agent
      </button>
    </span>
  )
}
