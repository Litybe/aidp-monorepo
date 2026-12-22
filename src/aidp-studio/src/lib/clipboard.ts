import { useEffect, useState } from 'react'
import { showToast } from './toast'

const COPIED_MS = 1500

/** `execCommand` copy through a temporary textarea; the focus goes back where it was. */
function copyFallback(text: string): boolean {
  const focused = document.activeElement
  const area = document.createElement('textarea')
  area.value = text
  area.style.position = 'fixed'
  area.style.opacity = '0'
  document.body.appendChild(area)
  try {
    area.select()
    return document.execCommand('copy')
  } catch {
    return false
  } finally {
    area.remove()
    if (focused instanceof HTMLElement) focused.focus({ preventScroll: true })
  }
}

/** Copies a text and says whether it worked. `navigator.clipboard` is missing outside a secure context (plain http on the LAN). */
export async function copyText(text: string): Promise<boolean> {
  if (!navigator.clipboard?.writeText) return copyFallback(text)
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    return copyFallback(text)
  }
}

/** Copies a text; only a failure shows a toast. */
export const copyOrTell = (text: string) => void copyText(text).then((ok) => ok || showToast('Copie impossible'))

/** Copies a text; `copied` stays true for 1.5 s, a failure shows a toast. */
export function useCopy(): { copied: boolean; copy: (text: string) => void } {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timer = window.setTimeout(() => setCopied(false), COPIED_MS)
    return () => window.clearTimeout(timer)
  }, [copied])
  const copy = (text: string) => void copyText(text).then((ok) => (ok ? setCopied(true) : showToast('Copie impossible')))
  return { copied, copy }
}
