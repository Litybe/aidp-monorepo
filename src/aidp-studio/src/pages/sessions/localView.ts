import { apiPost } from '../../api/actions'
import { apiBase } from '../../api/base'

/** A local file the daemon can show in the browser tab: HTML or SVG. */
export const VIEWABLE_FILE = /\.(html?|svg)$/i

interface LocalViewReply {
  url: string
}

/** Registers `absolutePath` with the daemon and returns the address of its view, absolute so a child webview can load it. */
export async function localViewUrl(absolutePath: string): Promise<string> {
  const reply = await apiPost<LocalViewReply>('/local-view', { path: absolutePath })
  return new URL(`${apiBase().replace(/\/api$/, '')}${reply.url}`, window.location.href).href
}
