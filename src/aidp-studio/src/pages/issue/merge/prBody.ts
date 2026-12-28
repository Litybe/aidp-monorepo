// What the merge decision reads in the PR itself: the images of its description, and the reports
// the agents post on it (comments and reviews opened by an HTML marker, `<!-- name … -->`).

import type { PrDetail } from '../../../api/generated/PrDetail'

export interface PrMedia {
  alt: string
  src: string
  /** The line ending with « : » that introduces the image. */
  caption: string
}

const IMAGE_LINE = /^!\[([^\]]*)\]\((https?:[^\s)]+)\)$/
const HEADING = /^#{1,6}\s/
const FENCE = /^\s*(```|~~~)/

/** The images standing alone on a line, and the description without them (nor the sections they emptied). */
export function splitDescription(description: string): { media: PrMedia[]; text: string } {
  const sections: string[][] = [[]]
  const code = new Set<string[]>()
  let fenced = false
  for (const line of description.split(/\r?\n/)) {
    if (!fenced && HEADING.test(line)) sections.push([line])
    else sections[sections.length - 1]?.push(line)
    if (FENCE.test(line)) {
      fenced = !fenced
      const current = sections[sections.length - 1]
      if (current) code.add(current)
    }
  }
  const media: PrMedia[] = []
  const kept: string[] = []
  for (const section of sections) {
    const lines: string[] = []
    let had = false
    // A section holding a code block is kept as written: its image lines may be part of the code.
    for (const line of section) {
      const image = code.has(section) ? null : IMAGE_LINE.exec(line.trim())
      if (!image) {
        lines.push(line)
        continue
      }
      had = true
      let caption = ''
      const before = lines[lines.length - 1]?.trim() ?? ''
      if (before.endsWith(':') && !HEADING.test(before)) {
        caption = before.slice(0, -1).trim()
        lines.pop()
      }
      media.push({ alt: image[1] ?? '', src: image[2] ?? '', caption })
    }
    const emptied = had && lines.every((line) => line.trim() === '' || HEADING.test(line))
    if (!emptied) kept.push(...lines)
  }
  return { media, text: kept.join('\n').trim() }
}

/** `issue-12-ca4b.gif` proves CA-4 of issue 12; a file of another issue, or without a number, proves none. */
export function criterionOfMedia(src: string, issue: number | null | undefined): string | null {
  const name = src.split(/[?#]/)[0]?.split('/').pop() ?? ''
  const named = /issue[-_](\d+)/i.exec(name)
  if (named && Number(named[1]) !== issue) return null
  const criterion = /(?:^|[-_])ca[-_]?0*(\d+)/i.exec(name)
  return criterion ? `CA-${criterion[1] ?? ''}` : null
}

export interface PrReport {
  kind: string
  title: string
  body: string
  at: string
  /** Why the report may not describe the current head; empty when it does. */
  stale: string
}

const MARKER = /^\s*<!--\s*([A-Za-z][\w:-]*)([^>]*?)-->/

/** The latest report of each marker, newest first. */
export function prReports(detail: PrDetail): PrReport[] {
  const head = detail.status.head.sha ?? ''
  const pushed = detail.commits[detail.commits.length - 1]?.authoredDate ?? ''
  const posts = [
    ...detail.comments.map((post) => ({ ...post, at: post.createdAt, commit: '' })),
    ...detail.reviews.filter((post) => post.state !== 'PENDING' && post.state !== 'DISMISSED').map((post) => ({ ...post, at: post.submittedAt ?? '', commit: post.commitSha ?? '' })),
  ].sort((a, b) => b.at.localeCompare(a.at))
  const out = new Map<string, PrReport>()
  for (const post of posts) {
    const text = post.points.map((point) => point.body).join('\n\n')
    const marker = MARKER.exec(text)
    const kind = marker?.[1]
    if (!marker || !kind || out.has(kind)) continue
    const body = text.slice(marker[0].length).trim()
    const title = /^#{1,6}\s+(.+)$/m.exec(body)?.[1] ?? kind
    const read = /head=([0-9a-f]{7,40})/i.exec(marker[2] ?? '')?.[1] ?? post.commit
    const stale = head && read ? (head.startsWith(read) ? '' : `porte sur ${read.slice(0, 7)}, pas sur la tête`) : post.at < pushed ? 'publié avant le dernier commit' : ''
    out.set(kind, { kind, title, body, at: post.at, stale })
  }
  return [...out.values()]
}
