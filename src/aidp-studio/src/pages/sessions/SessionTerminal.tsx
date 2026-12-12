import { IS_DESK } from '../../api/base'
import type { DaemonTerminal } from '../../api/terminals'
import { DeskRemotePane } from '../terminals/DeskRemotePane'
import { TerminalPane } from './TerminalPane'

/** A session terminal: the Desk draws its own grid, web and android keep the text pane. */
export function SessionTerminal({ terminal, onClose }: { terminal: DaemonTerminal; onClose?: (() => void) | undefined }) {
  return IS_DESK ? <DeskRemotePane terminal={terminal} onClose={onClose} /> : <TerminalPane terminal={terminal} {...(onClose && { onClose })} />
}
