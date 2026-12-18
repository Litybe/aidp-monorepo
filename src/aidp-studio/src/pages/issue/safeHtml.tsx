import { Fragment, type ReactNode } from 'react'

/** The only tags that render. Everything else (`<script>`, `<a>`, `<img>`, `<svg>`…) stays literal text, and every attribute is dropped except `open` on `<details>`. */
const ALLOWED = new Set(['details', 'summary', 'kbd', 'mark', 'sup', 'sub', 'br', 'hr', 'code', 'pre', 'b', 'strong', 'i', 'em', 's', 'del', 'u', 'span'])
const VOID = new Set(['br', 'hr'])
export const HTML_MAX_DEPTH = 6

type HtmlNode = string | { tag: string; open: boolean; children: HtmlNode[] }

/** A backtick span is skipped (its tags are code), then any tag. */
const TOKEN = /(`[^`]+`)|<(\/?)([a-zA-Z][a-zA-Z0-9]*)((?:\s[^<>]*)?)>/g

export function hasHtmlTag(text: string): boolean {
  return /<[a-zA-Z/]/.test(text)
}

/** Starts a `<details>` block that closes before the end of the text: the one HTML shape that spans blank lines. */
export function detailsBlockEnd(lines: string[], start: number): number {
  let depth = 0
  for (let index = start; index < lines.length; index += 1) {
    for (const match of (lines[index] ?? '').matchAll(/<(\/?)details(?:\s[^<>]*)?>/gi)) {
      depth += match[1] ? -1 : 1
      if (depth <= 0) return index
    }
  }
  return -1
}

function parse(text: string): HtmlNode[] {
  const root: { children: HtmlNode[] } = { children: [] }
  const stack: { tag: string; open: boolean; children: HtmlNode[] }[] = []
  const add = (node: HtmlNode) => {
    const siblings = (stack.at(-1) ?? root).children
    if (typeof node === 'string' && typeof siblings.at(-1) === 'string') siblings[siblings.length - 1] = (siblings.at(-1) as string) + node
    else siblings.push(node)
  }
  let last = 0
  for (const match of text.matchAll(TOKEN)) {
    add(text.slice(last, match.index))
    last = match.index + match[0].length
    const [raw, code, closing, name = '', attrs = ''] = match
    const tag = name.toLowerCase()
    if (code || !ALLOWED.has(tag)) add(raw)
    else if (closing) {
      const at = stack.findLastIndex((node) => node.tag === tag)
      if (at < 0) add(raw)
      else stack.length = at
    } else if (VOID.has(tag)) add({ tag, open: false, children: [] })
    else if (stack.length >= HTML_MAX_DEPTH) add(raw)
    else {
      const node = { tag, open: tag === 'details' && /(?:^|\s)open(?:\s|=|$)/i.test(attrs), children: [] }
      add(node)
      stack.push(node)
    }
  }
  add(text.slice(last))
  return root.children
}

const CODE = 'rounded-xs bg-raised px-1 font-mono text-[0.8125rem]'

function render(nodes: HtmlNode[], inline: (text: string) => ReactNode): ReactNode {
  return nodes.map((node, index) => {
    if (typeof node === 'string') return <Fragment key={index}>{inline(node)}</Fragment>
    const kids = render(node.children, inline)
    switch (node.tag) {
      case 'details':
        return <details key={index} open={node.open} className="rounded-sm border border-line px-2 py-1">{kids}</details>
      case 'summary':
        return <summary key={index} className="cursor-pointer font-medium text-ink">{kids}</summary>
      case 'kbd':
        return <kbd key={index} className="rounded-xs border border-line bg-raised px-1 font-mono text-xs">{kids}</kbd>
      case 'mark':
        return <mark key={index} className="rounded-xs bg-accent-soft px-0.5 text-ink">{kids}</mark>
      case 'pre':
        return <pre key={index} className="overflow-auto rounded-sm border border-line bg-raised p-2 font-mono text-xs whitespace-pre text-ink">{kids}</pre>
      case 'code':
        return <code key={index} className={CODE}>{kids}</code>
      case 'br':
        return <br key={index} />
      case 'hr':
        return <hr key={index} className="my-2 border-line" />
      case 'b':
      case 'strong':
        return <strong key={index}>{kids}</strong>
      case 'i':
      case 'em':
        return <em key={index}>{kids}</em>
      case 's':
      case 'del':
        return <del key={index}>{kids}</del>
      case 'u':
        return <u key={index}>{kids}</u>
      case 'sup':
        return <sup key={index}>{kids}</sup>
      case 'sub':
        return <sub key={index}>{kids}</sub>
      default:
        return <span key={index}>{kids}</span>
    }
  })
}

/** The sanitised HTML subset as React elements (no `dangerouslySetInnerHTML`); text between tags goes through `inline`. */
export function renderHtml(text: string, inline: (text: string) => ReactNode): ReactNode {
  return render(parse(text), inline)
}
