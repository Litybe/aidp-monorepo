import { apiPost } from '../../api/http'
import { apiBase } from '../../api/base'

/** A local file the daemon can show in the browser tab: HTML or SVG, with the `?query#fragment` its address may carry. */
export const VIEWABLE_FILE = /\.(html?|svg)(?:[?#].*)?$/i
const SUFFIX = /(?<=\.(?:html?|svg))[?#].*$/i

/** The file alone, without the `?query#fragment` of its address. */
export const withoutSuffix = (path: string): string => path.replace(SUFFIX, '')

/** Text put in the composer (`detail`) by a page shown in the chat or by the terminal. */
export const CHAT_INSERT_EVENT = 'aidp:chat-insert'

interface LocalViewReply {
  url: string
}

/** Registers `absolutePath` with the daemon and returns the address of its view, absolute so a child webview can load it. */
export async function localViewUrl(absolutePath: string): Promise<string> {
  const reply = await apiPost<LocalViewReply>('/local-view', { path: withoutSuffix(absolutePath) })
  return new URL(`${apiBase().replace(/\/api$/, '')}${reply.url}`, window.location.href).href + (SUFFIX.exec(absolutePath)?.[0] ?? '')
}
