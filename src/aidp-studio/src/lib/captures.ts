export interface CaptureFile {
  path: string
  kind: string
}

/** Captures shown before the « Afficher les autres » button. */
export const CAPTURE_CAP = 6

/** PNG and GIF only, the animated ones first (they show a movement), each group in its original order. */
export function orderCaptures<T extends CaptureFile>(files: readonly T[]): T[] {
  const gifs = files.filter((file) => file.kind === 'gif')
  const pngs = files.filter((file) => file.kind === 'png')
  return [...gifs, ...pngs]
}

/** `issue-2-ca1/after.png` → `after.png`. */
export function captureLabel(path: string): string {
  return path.slice(path.lastIndexOf('/') + 1)
}
