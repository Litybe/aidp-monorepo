import { setSessionKind, useUiPrefs } from '../api/uiPrefs'
import { Segmented } from './ui/Segmented'

const KINDS = [['all', 'Tout'], ['chats', 'Chats'], ['workflows', 'Workflows']] as const

/** Tout / Chats / Workflows: one choice shared by the sidebar and the sessions page. */
export function SessionKindFilter({ className }: { className?: string }) {
  return <Segmented label="Type de sessions" choices={KINDS} value={useUiPrefs().sessionKind} onChange={setSessionKind} {...(className ? { className } : {})} />
}
