import { getState, openShell, term } from '../terminals/deskTerm'

const shells = new Map<string, Promise<number>>()

/** The shell of a session, opened in its folder on first use and reused while its tab lives. */
export function sessionShell(sessionId: string, cwd: string): Promise<number> {
  const known = shells.get(sessionId)
  if (known) return known.then((id) => (getState().tabs.some((tab) => tab.id === id) ? id : reopen(sessionId, cwd)))
  return reopen(sessionId, cwd)
}

function reopen(sessionId: string, cwd: string): Promise<number> {
  const opened = openShell(cwd, 'Session')
  shells.set(sessionId, opened)
  opened.catch(() => shells.delete(sessionId))
  return opened
}

/** Keystrokes for a command: every line ends with Enter (`\r`), so it runs at once. */
export const commandInput = (command: string): string => `${command.replace(/\r?\n+$/, '').replace(/\r?\n/g, '\r')}\r`

/** Types `command` into the session's shell, opening it first. */
export async function runInSessionShell(sessionId: string, cwd: string, command: string): Promise<void> {
  const id = await sessionShell(sessionId, cwd)
  await term('term_input', { id, data: commandInput(command) })
}
