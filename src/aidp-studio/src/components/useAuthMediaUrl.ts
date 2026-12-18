import { useEffect, useState } from 'react'
import { authFetch, useHasToken } from '../api/auth'

/** The URL an `<audio>`/`<video>` can load: `url` itself without a token (native Range streaming), else a blob URL fetched with the Bearer header and revoked on unmount; null while loading. */
export function useAuthMediaUrl(url: string): string | null {
  const hasToken = useHasToken()
  const [blobUrl, setBlobUrl] = useState<string | null>(null)
  useEffect(() => {
    if (!hasToken) return
    const controller = new AbortController()
    let made: string | null = null
    void authFetch(url, { signal: controller.signal })
      .then((response) => (response.ok ? response.blob() : null))
      .then((blob) => {
        if (!blob || controller.signal.aborted) return
        made = URL.createObjectURL(blob)
        setBlobUrl(made)
      })
      .catch(() => undefined)
    return () => {
      controller.abort()
      if (made) URL.revokeObjectURL(made)
      setBlobUrl(null)
    }
  }, [hasToken, url])
  return hasToken ? blobUrl : url
}
