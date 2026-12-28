import { useState } from 'react'
import type { PrDetail } from '../../api/generated/PrDetail'
import { apiGet } from '../../api/http'

export type RefLink =
  | { kind: 'pr' | 'issue'; owner: string; repo: string; number: number; label: string; url: string }
  | { kind: 'linear'; workspace: string; key: string; label: string; url: string }

const GH_REF = /^https:\/\/github\.com\/([\w.-]+)\/([\w.-]+)\/(pull|issues)\/(\d+)(?:[/?#].*)?$/i
const LINEAR_REF = /^https:\/\/linear\.app\/([\w-]+)\/issue\/([\w-]+)(?:[/?#].*)?$/i

/** A GitHub PR/issue or Linear issue URL as a compact reference, or null. */
export function parseRefLink(url: string): RefLink | null {
  const u = url.trim()
  const gh = GH_REF.exec(u)
  if (gh) {
    const [, owner = '', repo = '', type = '', num = ''] = gh
    return { kind: type.toLowerCase() === 'pull' ? 'pr' : 'issue', owner, repo, number: Number(num), label: `${owner}/${repo}#${num}`, url: u }
  }
  const lin = LINEAR_REF.exec(u)
  if (lin) return { kind: 'linear', workspace: lin[1] ?? '', key: lin[2] ?? '', label: lin[2] ?? '', url: u }
  return null
}

const KIND = { pr: 'PR GitHub', issue: 'Issue GitHub', linear: 'Linear' } as const

/** Inline reference chip; hover or focus shows a discreet popover (a PR title is fetched once, silently). */
export function LinkChip({ refLink }: { refLink: RefLink }) {
  const [open, setOpen] = useState(false)
  const [title, setTitle] = useState<string | null>(null)
  const [asked, setAsked] = useState(false)
  const show = () => {
    setOpen(true)
    if (asked || refLink.kind !== 'pr') return
    setAsked(true)
    apiGet<PrDetail>(`/prs/detail?repo=${encodeURIComponent(`${refLink.owner}/${refLink.repo}`)}&number=${refLink.number}`)
      .then((d) => setTitle(d.status.title))
      .catch(() => undefined)
  }
  const where = refLink.kind === 'linear' ? refLink.workspace : `${refLink.owner}/${refLink.repo}`
  return (
    <span className="relative inline-block max-w-full align-bottom" onMouseEnter={show} onMouseLeave={() => setOpen(false)}>
      <a href={refLink.url} target="_blank" rel="noreferrer noopener" onFocus={show} onBlur={() => setOpen(false)} title={refLink.label} className="inline-flex max-w-full items-center gap-1 truncate rounded-sm border border-line bg-raised px-1.5 py-0.5 font-mono text-xs text-ink hover:border-accent">
        {refLink.label}
      </a>
      {open ? (
        <span role="tooltip" className="pointer-events-none absolute top-full left-0 z-10 mt-1 flex w-max max-w-xs flex-col rounded-sm border border-line bg-card px-2 py-1 text-xs text-ink-muted shadow-md">
          <span className="text-ink">{KIND[refLink.kind]}</span>
          <span>{where}</span>
          {title ? <span className="truncate">{title}</span> : null}
        </span>
      ) : null}
    </span>
  )
}
