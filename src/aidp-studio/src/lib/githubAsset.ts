import { apiBase } from '../api/base'

const BLOB = /^https:\/\/github\.com\/([^/]+\/[^/]+)\/(?:blob|raw)\/([^?#]+)/
const RAW = /^https:\/\/raw\.githubusercontent\.com\//

/**
 * The daemon proxy URL of a file kept in a GitHub repository: the browser is not signed in, so a
 * private repository answers 404 to the direct address. Null for any other URL.
 */
export function githubFileSrc(src: string): string | null {
  const blob = BLOB.exec(src)
  const raw = blob ? `https://raw.githubusercontent.com/${blob[1]}/${blob[2]}` : RAW.test(src) ? src : null
  return raw ? `${apiBase()}/github/asset?url=${encodeURIComponent(raw)}` : null
}
