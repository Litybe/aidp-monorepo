export type DevAction = 'start' | 'stop' | 'status' | 'smoke' | 'release'
export type Bump = 'patch' | 'minor' | 'major'

export const BUMPS: readonly { id: Bump; label: string }[] = [
  { id: 'patch', label: 'patch' },
  { id: 'minor', label: 'minor' },
  { id: 'major', label: 'major' },
]

const NAME = /^[A-Za-z0-9._-]+$/
/** A Windows path with no character the shell would interpret. */
const WIN_PATH = /^[A-Za-z]:[\\/][^"'`$;&|<>%^\r\n]*$/

/** `-Name x` for a bare name, `-Path "p"` for a path, null for anything else. */
function targetArgs(target: string): string | null {
  const t = target.trim().replace(/[\\/]+$/, '')
  if (NAME.test(t)) return `-Name ${t}`
  return WIN_PATH.test(`${t}\\`) ? `-Path "${t}"` : null
}

/** The line typed into the Desk terminal; null when the repo or the target is not safe to quote. The scripts hold all the logic. */
export function devCommand(repo: string, action: DevAction, target: string, bump: Bump = 'patch'): string | null {
  const root = repo.trim().replace(/[\\/]+$/, '')
  if (!WIN_PATH.test(`${root}\\`)) return null
  const run = (script: string, args: string) => `powershell -NoProfile -ExecutionPolicy Bypass -File "${root}\\scripts\\${script}" ${args}`
  if (action === 'release') return run('release.ps1', `-Bump ${bump}`)
  const who = targetArgs(target)
  if (!who) return null
  const flag = { start: '', stop: ' -Stop', status: ' -Status', smoke: ' -Smoke' }[action]
  return run('dev.ps1', `${who}${flag}`)
}
