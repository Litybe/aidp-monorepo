import type { StreamLine } from '../../api/types'

export const MAX_IMAGE_BYTES = 5 * 1024 * 1024
export const MAX_FILE_BYTES = 10 * 1024 * 1024
const IMAGE_TYPES = new Set(['image/png', 'image/jpeg', 'image/gif', 'image/webp'])

/** A file waiting in the composer: an image is sent inline, any other file is uploaded first. */
export interface Attached {
  id: number
  file: File
  /** `data:` URL of an image, for its thumbnail. */
  preview: string | null
}

/** What the composer hands over on send. */
export interface ComposerMessage {
  text: string
  files: Attached[]
  links: string[]
}

/** A message shown before the daemon echoes it. `base` is how many user lines the stream had at send time. */
export interface Pending {
  id: number
  text: string
  images: string[]
  base: number
}

export const isImageFile = (file: File): boolean => IMAGE_TYPES.has(file.type)

/** Why a file cannot be attached, or null. */
export function refusalOf(file: File): string | null {
  if (isImageFile(file) && file.size > MAX_IMAGE_BYTES) return `${file.name} : image de plus de 5 Mo`
  if (file.size > MAX_FILE_BYTES) return `${file.name} : fichier de plus de 10 Mo`
  return null
}

/** The base64 payload of a file, without the `data:` prefix. */
export function readDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.onerror = () => reject(new Error(`lecture impossible : ${file.name}`))
    reader.readAsDataURL(file)
  })
}

export const base64Of = (dataUrl: string): string => dataUrl.slice(dataUrl.indexOf(',') + 1)

const dataUrlOf = async (item: Attached) => item.preview ?? (await readDataUrl(item.file))

/** An image as the daemon takes it (`attachments`). */
export const imagePayload = async (item: Attached) => ({ mediaType: item.file.type, dataBase64: base64Of(await dataUrlOf(item)) })

/** Any other file as the daemon takes it (`files`, or an upload). */
export const filePayload = async (item: Attached) => ({ filename: item.file.name, dataBase64: base64Of(await dataUrlOf(item)) })

/** The message text with the paths of the uploaded files appended. */
export function textWithFiles(text: string, paths: readonly string[]): string {
  if (paths.length === 0) return text
  return `${text}${text ? '\n\n' : ''}Fichiers joints :\n${paths.map((path) => `- ${path}`).join('\n')}`
}

/** The message text with external links appended. */
export function textWithLinks(text: string, urls: readonly string[]): string {
  if (urls.length === 0) return text
  return `${text}${text ? '\n\n' : ''}Liens :\n${urls.map((url) => `- ${url}`).join('\n')}`
}

/** A valid http(s) URL (`https://` is added when the scheme is missing), or null. */
export function normalizeUrl(raw: string): string | null {
  const value = raw.trim()
  if (!value || /\s/.test(value)) return null
  try {
    const url = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(value) ? value : `https://${value}`)
    return (url.protocol === 'http:' || url.protocol === 'https:') && url.hostname.includes('.') ? url.href : null
  } catch {
    return null
  }
}

/**
 * The stream lines plus the sent messages the daemon has not echoed yet. A pending message is echoed once the stream
 * holds more user lines than when it was sent (the n-th pending needs `base + n` of them).
 */
export function withPending(lines: readonly StreamLine[], pending: readonly Pending[]): { lines: StreamLine[]; open: Pending[] } {
  const users = lines.filter((line) => line.kind === 'user').length
  const echoed = pending[0] ? Math.max(0, users - pending[0].base) : 0
  const open = pending.slice(echoed)
  const extra: StreamLine[] = open.flatMap((entry) => [
    { id: -1000 - entry.id, kind: 'user' as const, text: entry.text },
    ...entry.images.map((src, n) => ({ id: -100000 - entry.id * 100 - n, kind: 'image' as const, text: src })),
  ])
  return { lines: extra.length ? [...lines, ...extra] : [...lines], open }
}
