import { MobileSessionList } from './MobileSessionList'
import { SessionTerminal } from './SessionTerminal'
import { saveWorkspace, useWorkspace } from './sessionMeta'
import { useDaemonTerminals } from '../../api/terminals'

/** The sessions list; a conversation opens on `/sessions/$id` (`SessionPage`). A terminal picked in the sidebar shows above the list. */
export default function SessionsPage() {
  const ws = useWorkspace()
  const terminals = useDaemonTerminals().data ?? []
  const terminal = ws.activeId?.startsWith('term:') ? terminals.find((t) => t.id === ws.activeId?.slice(5)) : undefined
  return (
    <div className="space-y-3">
      {terminal ? <SessionTerminal terminal={terminal} onClose={() => saveWorkspace({ ...ws, openIds: ws.openIds.filter((id) => id !== ws.activeId), activeId: null })} /> : null}
      <MobileSessionList />
    </div>
  )
}
