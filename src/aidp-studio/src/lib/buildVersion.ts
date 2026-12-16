import { apiGet } from '../api/client'

export const BUILD_VERSION = __APP_VERSION__
const TRIED_KEY = 'aidp-studio.reload-for'

/** Only the web build served by the daemon is replaced under the page: the embedded desk build and the APK carry their own files. */
const servedByDaemon = (): boolean => import.meta.env.MODE !== 'desk' && import.meta.env.MODE !== 'android'

/**
 * The daemon runs another version than this page was built for (an update replaced the served build):
 * reload to fetch the new one, once per daemon version, so a build that stays different never loops.
 */
export async function reloadIfStale(): Promise<boolean> {
  if (!servedByDaemon()) return false
  try {
    const { version } = await apiGet<{ version?: string }>('/health')
    if (!version || version === BUILD_VERSION || sessionStorage.getItem(TRIED_KEY) === version) return false
    sessionStorage.setItem(TRIED_KEY, version)
    location.reload()
    return true
  } catch {
    return false
  }
}
