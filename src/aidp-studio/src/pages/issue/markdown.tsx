import { Button } from '../../components/ui/Button'
import { AuthImage } from '../../components/AuthImage'
import { githubFileSrc } from '../../lib/githubAsset'
import { createContext, Fragment, type ReactNode, useContext, useEffect, useMemo, useState } from 'react'
import { useCopy } from '../../lib/clipboard'
import { IS_DESK } from '../../api/base'
import { CopyButton } from '../../components/CopyButton'
import { ImageLightbox } from '../../components/ImageLightbox'
import { Icon, type IconName } from '../../components/ui/Icon'
import { openExternal, SESSION_BROWSER_LINK } from '../../desk/native'
import { VIEWABLE_FILE, withoutSuffix } from '../sessions/localView'
import { extensionOf, highlight } from './codeHighlight'
import { EmbedCard, parseEmbedUrl, type Embed } from '../sessions/EmbedCards'
import { ConnectionsCard, ThemeCard } from '../sessions/InteractiveCards'
import { LocalViewCard } from '../sessions/LocalViewCard'
import { LinkChip, parseRefLink } from '../sessions/LinkChip'
import { UnityChatCard } from '../sessions/UnityChatCard'
import { CARD_BODY, ChatCard } from '../sessions/ChatCard'
import { MAX_UNITY_DIRECTIVES, parseUnityDirective, unityRefKey, unityRefsOf, type UnityRef } from '../sessions/unityRefs'
import { AudioCard, FileCard, VideoCard } from '../sessions/MediaCards'
import { DiagramBlock, download } from './diagramView'
import { MathView } from './mathRender'
import { detailsBlockEnd, hasHtmlTag, renderHtml } from './safeHtml'

/** Artefacts above this size are folded behind a card and shown as plain text: a light renderer is for notes, not megabytes. */
export const MARKDOWN_MAX_CHARS = 200_000
/** A fenced block this long (lines or characters) becomes a folded artefact card in a finished chat answer. */
export const CODE_ARTIFACT_MIN_LINES = 48
export const CODE_ARTIFACT_MIN_CHARS = 3000

/** Order matters: `***`, then `**`, then `*`. */
/** `$x$` math: the opening `$` is not followed by a space, the closing one not preceded by a space nor followed by a digit (so `$5 et $10` stays text). */
const MARKS = /`[^`]+`|\$(?=[^\s$])(?:[^$\n\\]|\\.)*?(?<=[^\s\\])\$(?!\d)|!\[[^\]]*\]\([^\s)]+\)|\*\*\*[^*]+\*\*\*|\*\*[^*]+\*\*|~~[^~]+~~|\*[^*\s][^*]*\*|\[[^\]]+\]\([^\s)]+\)|https?:\/\/[^\s<>`]+/
/** Text files an agent cites and that open in a click: web pages and their sources first, then the usual project files. */
const FILE_EXT = '(?:html?|svg|css|scss|less|[cm]?jsx?|[cm]?tsx?|vue|svelte|astro|php|json|xml|md|markdown|txt|csv|log|ya?ml|toml|sql|rs|cs|py|sh|ps1|shader|hlsl)'
/** `:42`, `:42-50`, then the `#fragment` of a page. */
const FILE_END = '(?::\\d+(?:-\\d+)?)*(?:#[\\w,.=&-]*\\w)?'
/** A bare path in a text: `W:\\out\\page.html`, `file:///W:/out/page.html#dark`. A Unix path needs a link or backticks (it looks like a route). */
const BARE_FILE = `(?<![\\w/:])(?:file:///|[A-Za-z]:[\\\\/])[^\\s<>\`"'|*?()[\\]]*\\.${FILE_EXT}${FILE_END}(?!\\w|\\.\\w)`
const INLINE = new RegExp(`(${MARKS.source}|${BARE_FILE})`, 'g')
const CITED_FILE = new RegExp(`\\.${FILE_EXT}${FILE_END}$`, 'i')
/** An inline code that holds a path but is a command, a glob or a cut path. */
const NOT_ONE_FILE = /\.\w+\s|[*<>|"{}…]|\.{3}/
const HTTP = /^https?:\/\//i
/** A repo-relative file (`src/foo/bar.ts`, `bar.ts:42`): no scheme, an extension, an optional line. */
const RELATIVE_FILE = /^(?![a-zA-Z][a-zA-Z0-9+.-]*:)[\w@.\-/\\]+\.[A-Za-z0-9]+(?::\d+(?:-\d+)?)*$/

/** A local file path (drive letter `X:/` `X:\`, or absolute `/…`): chat images from the daemon already show a thumbnail. */
export function isLocalPath(source: string): boolean {
  return /^([a-zA-Z]:[/\\]|\/(?!\/)|\\)/.test(source.trim())
}

/** Set by a session page: opens an http(s) address or a local HTML/SVG file in its browser tab. */
export interface SessionBrowser {
  open: (target: string) => void
  localViewUrl: (path: string) => Promise<string>
}
export const SessionBrowserContext = createContext<SessionBrowser | null>(null)

/** An http(s) link. In a Desk session page a plain click shows it in the browser tab; Ctrl/Cmd+click or middle click goes to the system browser. */
function WebLink({ url, children }: { url: string; children: ReactNode }) {
  const browser = useContext(SessionBrowserContext)
  const inSession = IS_DESK && browser !== null
  return (
    <a
      href={url}
      target="_blank"
      rel="noreferrer noopener"
      className="text-accent underline"
      {...(inSession ? { [SESSION_BROWSER_LINK]: '' } : {})}
      onClick={inSession ? (event) => {
        if (event.ctrlKey || event.metaKey) return
        event.preventDefault()
        browser.open(url)
      } : undefined}
      onAuxClick={inSession ? (event) => {
        if (event.button !== 1) return
        event.preventDefault()
        void openExternal(url)
      } : undefined}
    >
      {children}
    </a>
  )
}

/** Set by a session page that can show a file in its side panel: local file links then become buttons. */
export const OpenLocalFileContext = createContext<((path: string) => void) | null>(null)

/** Set by a session page: the session whose files a `MEDIA:<path>` line shows. */
export const SessionIdContext = createContext<string | null>(null)

const MEDIA_LINE = /^\s*MEDIA:\s*(\S.*?)\s*$/
const IMAGE_EXT = /\.(png|jpe?g|gif|webp)$/i
const AUDIO_EXT = /\.(mp3|wav|ogg|m4a|flac|opus|aac)$/i
const VIDEO_EXT = /\.(mp4|mov|webm|mkv)$/i

/** The card of a `MEDIA:` or `::preview` line (`open` shows the page at once): images are already shown by the chat, so none here. */
function MediaLine({ path, text, open = false }: { path: string; text: string; open?: boolean }) {
  const sessionId = useContext(SessionIdContext)
  const browser = useContext(SessionBrowserContext)
  if (sessionId === null) return <p>{text}</p>
  if (IMAGE_EXT.test(path)) return null
  if (browser !== null && VIEWABLE_FILE.test(path)) return <LocalViewCard path={path} initiallyOpen={open} />
  if (AUDIO_EXT.test(path)) return <AudioCard sessionId={sessionId} path={path} />
  if (VIDEO_EXT.test(path)) return <VideoCard sessionId={sessionId} path={path} />
  return <FileCard sessionId={sessionId} path={path} isDir={/[\\/]$/.test(path)} />
}

/** The file a markdown link points at (`file://`, local path or relative file), without `:line`; null for anything else. */
export function localFileOf(url: string): string | null {
  let path = url.trim()
  if (/^file:\/\//i.test(path)) {
    path = path.replace(/^file:\/\/\/?/i, '')
    if (!/^[a-zA-Z]:/.test(path)) path = `/${path}`
  } else if (!isLocalPath(path) && !RELATIVE_FILE.test(withoutSuffix(path))) return null
  try {
    path = decodeURI(path)
  } catch {
    /* garder brut */
  }
  return path.replace(/(?::\d+(?:-\d+)?)+$|#L\d+.*$/, '')
}

/** The file an inline code cites: a path with a folder, or a page alone (`index.html`); null for code, a command or a glob. */
function citedFile(code: string): string | null {
  const text = code.trim()
  if (!CITED_FILE.test(text) || NOT_ONE_FILE.test(text)) return null
  return /[/\\]/.test(text) || VIEWABLE_FILE.test(text) ? localFileOf(text) : null
}

/** The local HTML/SVG files a text shows: linked with `[label](path)`, or cited by their absolute path. */
function viewableFilesOf(text: string): string[] {
  return text.replace(/\*+/g, '').split(INLINE).flatMap((part, index) => {
    if (index % 2 === 0) return []
    const link = /^\[[^\]]+\]\(([^\s)]+)\)$/.exec(part)
    const file = link ? localFileOf(link[1] ?? '') : part.startsWith('`') ? citedFile(part.slice(1, -1)) : localFileOf(part)
    return file !== null && VIEWABLE_FILE.test(file) && (link || isLocalPath(file)) ? [file] : []
  })
}

/** The pages each block of a message shows as cards, each page once per message. */
function viewCardsOf(blocks: readonly Block[]): string[][] {
  const seen = new Set<string>()
  return blocks.map((block) => {
    const text = block.type === 'paragraph' ? block.text : block.type === 'list' ? block.items.join('\n') : ''
    return viewableFilesOf(text).filter((file) => {
      const key = file.replace(/\\/g, '/').toLowerCase()
      return !seen.has(key) && seen.add(key)
    })
  })
}

function LocalFile({ path, label }: { path: string; label: ReactNode }) {
  const open = useContext(OpenLocalFileContext)
  const browser = useContext(SessionBrowserContext)
  if (open === null) return <code className="rounded-xs bg-raised px-1 font-mono text-[0.8125rem]">{label}</code>
  const viewable = browser !== null && VIEWABLE_FILE.test(path)
  return (
    <Button variant="bare" title={viewable ? 'Ouvrir dans le navigateur' : "Ouvrir l'aperçu"} className="max-w-full rounded-xs bg-raised px-1 text-left font-mono text-[0.8125rem] [overflow-wrap:anywhere] text-accent underline" onClick={() => (viewable ? browser.open(path) : open(path))}>
      {label}
    </Button>
  )
}

/** An http(s) image: a lazy thumbnail that opens full screen; a blocked or broken one falls back to a discreet link. */
export function RemoteImage({ alt, src }: { alt: string; src: string }) {
  const [state, setState] = useState<'ok' | 'failed' | 'open'>('ok')
  if (state === 'failed') {
    return (
      <a href={src} target="_blank" rel="noreferrer noopener" className="text-xs text-ink-muted underline">
        {alt ? `${alt} — ${src}` : src}
      </a>
    )
  }
  const saveRemote = () => {
    const a = document.createElement('a')
    a.href = src
    a.download = src.split(/[?#]/)[0]?.split('/').pop() || 'image'
    a.target = '_blank'
    a.rel = 'noreferrer noopener'
    a.click()
  }
  const proxied = githubFileSrc(src)
  const image = (className: string) => {
    const props = { alt, loading: 'lazy', decoding: 'async', referrerPolicy: 'no-referrer', className, onError: () => setState('failed') } as const
    return proxied ? <AuthImage src={proxied} {...props} /> : <img src={src} {...props} />
  }
  return (
    <>
      <Button variant="bare" title={alt || src} className="my-1 block max-w-full rounded-sm border border-line bg-card p-0.5" onClick={() => setState('open')}>
        {image('max-h-72 max-w-full object-contain')}
      </Button>
      {state === 'open' ? <ImageLightbox onClose={() => setState('ok')} title={alt || src} onDownload={saveRemote}>{image('max-h-full max-w-full object-contain')}</ImageLightbox> : null}
    </>
  )
}

/** Markdown inline syntax only (no HTML tags). */
function renderMarkdownInline(text: string): ReactNode[] {
  return text.split(INLINE).map((part, index) => {
    if (index % 2 === 1 && part.length > 2 && part.startsWith('$') && part.endsWith('$')) return <MathView key={index} expr={part.slice(1, -1)} display={false} />
    const image = /^!\[([^\]]*)\]\(([^\s)]+)\)$/.exec(part)
    if (image && isLocalPath(image[2] ?? '')) return <Fragment key={index} />
    if (image && HTTP.test(image[2] ?? '')) return <RemoteImage key={index} alt={image[1] ?? ''} src={image[2] ?? ''} />
    if (part.startsWith('`') && part.endsWith('`') && part.length > 2) {
      const file = citedFile(part.slice(1, -1))
      if (file !== null) return <LocalFile key={index} path={file} label={part.slice(1, -1)} />
      return (
        <code key={index} className="rounded-xs bg-raised px-1 font-mono text-[0.8125rem]">
          {part.slice(1, -1)}
        </code>
      )
    }
    if (part.startsWith('***') && part.endsWith('***') && part.length > 6) {
      return (
        <strong key={index}>
          <em>{renderMarkdownInline(part.slice(3, -3))}</em>
        </strong>
      )
    }
    if (part.startsWith('**') && part.endsWith('**') && part.length > 4) return <strong key={index}>{renderMarkdownInline(part.slice(2, -2))}</strong>
    if (part.startsWith('~~') && part.endsWith('~~') && part.length > 4) return <del key={index}>{renderMarkdownInline(part.slice(2, -2))}</del>
    if (part.startsWith('*') && part.endsWith('*') && part.length > 2) return <em key={index}>{renderMarkdownInline(part.slice(1, -1))}</em>
    const link = /^\[([^\]]+)\]\(([^\s)]+)\)$/.exec(part)
    if (link) {
      const url = link[2] ?? ''
      const ref = HTTP.test(url) ? parseRefLink(url) : null
      if (ref) return <LinkChip key={index} refLink={ref} />
      if (HTTP.test(url)) return <WebLink key={index} url={url}>{link[1]}</WebLink>
      const file = localFileOf(url)
      return file === null ? <Fragment key={index}>{link[1]}</Fragment> : <LocalFile key={index} path={file} label={link[1]} />
    }
    if (HTTP.test(part)) {
      let url = part
      const unmatched = (close: string, open: string) => url.endsWith(close) && url.split(close).length > url.split(open).length
      while (/[.,;:!?]$/.test(url) || unmatched(')', '(') || unmatched(']', '[')) url = url.slice(0, -1)
      const ref = parseRefLink(url)
      if (ref) return <Fragment key={index}><LinkChip refLink={ref} />{part.slice(url.length)}</Fragment>
      return (
        <Fragment key={index}>
          <WebLink url={url}>{url}</WebLink>
          {part.slice(url.length)}
        </Fragment>
      )
    }
    const file = index % 2 === 1 ? localFileOf(part) : null
    return file === null ? <Fragment key={index}>{part}</Fragment> : <LocalFile key={index} path={file} label={part} />
  })
}

/** Inline code, bold, italic, strike, images, links (http(s) or local files) and a safe HTML subset. Nothing is injected as HTML. */
export function renderInline(text: string): ReactNode {
  return hasHtmlTag(text) ? renderHtml(text, renderMarkdownInline) : renderMarkdownInline(text)
}

export type AlertKind = 'note' | 'tip' | 'important' | 'warning' | 'caution'
type Align = 'left' | 'center' | 'right' | undefined

type Block =
  | { type: 'heading'; level: number; text: string }
  | { type: 'code'; text: string; lang?: string }
  | { type: 'list'; ordered: boolean; items: string[] }
  | { type: 'quote'; text: string }
  | { type: 'alert'; kind: AlertKind; text: string }
  | { type: 'table'; head: string[]; align: Align[]; rows: string[][] }
  | { type: 'math'; text: string }
  | { type: 'html'; text: string }
  | { type: 'media'; path: string; text: string }
  | { type: 'embed'; embed: Embed }
  | { type: 'preview'; file: string }
  | { type: 'card'; card: 'theme' | 'connections' }
  | { type: 'unity'; ref: UnityRef }
  | { type: 'paragraph'; text: string }

const PREVIEW_LINE = /^\s*::preview\{\s*file=(?:"([^"]+)"|'([^']+)')\s*\}\s*$/
const CARD_LINE = /^\s*::(?:card\{\s*type=["'](theme|connections)["']\s*\}|(theme|connections))\s*$/

/** A line that is a block of its own (`::preview`, `::theme`, `::unity`, a bare embeddable URL). */
function standaloneBlock(line: string): Block | null {
  const preview = PREVIEW_LINE.exec(line)
  if (preview) return { type: 'preview', file: preview[1] ?? preview[2] ?? '' }
  const unity = parseUnityDirective(line)
  if (unity) return { type: 'unity', ref: unity }
  const card = CARD_LINE.exec(line)
  if (card) return { type: 'card', card: (card[1] ?? card[2]) as 'theme' | 'connections' }
  const embed = /^\s*https?:\/\/\S+\s*$/.test(line) ? parseEmbedUrl(line) : null
  return embed ? { type: 'embed', embed } : null
}

const BULLET = /^\s*[-*+]\s+(.*)$/
const NUMBERED = /^\s*\d+[.)]\s+(.*)$/
const ALERT = /^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*(.*)$/i
const TABLE_SEPARATOR = /^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$/

function cellsOf(line: string): string[] {
  return line
    .trim()
    .replace(/^\|/, '')
    .replace(/(?<!\\)\|$/, '')
    .split(/(?<!\\)\|/)
    .map((cell) => cell.trim().replace(/\\\|/g, '|'))
}

const isTableStart = (lines: string[], index: number): boolean => (lines[index] ?? '').includes('|') && TABLE_SEPARATOR.test(lines[index + 1] ?? '') && (lines[index + 1] ?? '').includes('|')

/** Splits Markdown into blocks: headings, fenced code, lists, quotes, alerts, tables, `<details>`, paragraphs. */
export function parseMarkdown(source: string): Block[] {
  const blocks: Block[] = []
  const lines = source.replace(/\r\n?/g, '\n').split('\n')
  let index = 0
  while (index < lines.length) {
    const line = lines[index] ?? ''
    if (line.trim() === '') {
      index += 1
      continue
    }
    if (line.trimStart().startsWith('```')) {
      const lang = line.trimStart().slice(3).trim().split(/\s+/)[0]?.toLowerCase() ?? ''
      const body: string[] = []
      index += 1
      while (index < lines.length && !(lines[index] ?? '').trimStart().startsWith('```')) {
        body.push(lines[index] ?? '')
        index += 1
      }
      index += 1
      blocks.push({ type: 'code', text: body.join('\n'), ...(lang ? { lang } : {}) })
      continue
    }
    if (line.trimStart().startsWith('$$')) {
      const first = line.trim().slice(2)
      let end = first.endsWith('$$') ? index : -1
      for (let next = index + 1; end < 0 && next < lines.length; next += 1) if ((lines[next] ?? '').trimEnd().endsWith('$$')) end = next
      if (end >= 0) {
        const body = end === index ? [first.slice(0, -2)] : [first, ...lines.slice(index + 1, end), (lines[end] ?? '').trim().slice(0, -2)]
        blocks.push({ type: 'math', text: body.join('\n').trim() })
        index = end + 1
        continue
      }
    }
    const media = MEDIA_LINE.exec(line)
    if (media) {
      blocks.push({ type: 'media', path: media[1] ?? '', text: line.trim() })
      index += 1
      continue
    }
    const standalone = standaloneBlock(line)
    if (standalone) {
      blocks.push(standalone)
      index += 1
      continue
    }
    const heading = /^(#{1,6})\s+(.*)$/.exec(line)
    if (heading) {
      blocks.push({ type: 'heading', level: (heading[1] ?? '#').length, text: heading[2] ?? '' })
      index += 1
      continue
    }
    if (isTableStart(lines, index)) {
      const head = cellsOf(line)
      const align = cellsOf(lines[index + 1] ?? '').map((cell): Align => (cell.startsWith(':') && cell.endsWith(':') ? 'center' : cell.endsWith(':') ? 'right' : cell.startsWith(':') ? 'left' : undefined))
      const rows: string[][] = []
      index += 2
      while (index < lines.length && (lines[index] ?? '').trim() !== '' && (lines[index] ?? '').includes('|')) {
        const cells = cellsOf(lines[index] ?? '')
        rows.push(head.map((_, column) => cells[column] ?? ''))
        index += 1
      }
      blocks.push({ type: 'table', head, align, rows })
      continue
    }
    if (/^<details[\s>]/i.test(line.trimStart())) {
      const end = detailsBlockEnd(lines, index)
      if (end >= 0) {
        blocks.push({ type: 'html', text: lines.slice(index, end + 1).join('\n') })
        index = end + 1
        continue
      }
    }
    const listPattern = BULLET.test(line) ? BULLET : NUMBERED.test(line) ? NUMBERED : null
    if (listPattern) {
      const items: string[] = []
      while (index < lines.length && listPattern.test(lines[index] ?? '')) {
        items.push(listPattern.exec(lines[index] ?? '')?.[1] ?? '')
        index += 1
      }
      blocks.push({ type: 'list', ordered: listPattern === NUMBERED, items })
      continue
    }
    if (line.startsWith('>')) {
      const body: string[] = []
      while (index < lines.length && (lines[index] ?? '').startsWith('>')) {
        body.push((lines[index] ?? '').replace(/^>\s?/, ''))
        index += 1
      }
      const alert = ALERT.exec(body[0] ?? '')
      if (alert) {
        const text = [alert[2] ?? '', ...body.slice(1)].filter(Boolean).join(' ')
        blocks.push({ type: 'alert', kind: (alert[1] ?? 'note').toLowerCase() as AlertKind, text })
      } else blocks.push({ type: 'quote', text: body.join(' ') })
      continue
    }
    const body: string[] = []
    while (index < lines.length) {
      const next = lines[index] ?? ''
      if (next.trim() === '' || next.trimStart().startsWith('```') || (body.length > 0 && next.trimStart().startsWith('$$')) || /^#{1,6}\s/.test(next) || MEDIA_LINE.test(next) || standaloneBlock(next) !== null || BULLET.test(next) || NUMBERED.test(next) || (body.length > 0 && isTableStart(lines, index))) break
      body.push(next)
      index += 1
    }
    blocks.push({ type: 'paragraph', text: body.join(' ') })
  }
  return blocks
}

/** Languages of a fenced block that a shell can run. */
const SHELL_LANGS = new Set(['bash', 'sh', 'zsh', 'shell', 'powershell', 'ps1', 'cmd'])
export const isShellLang = (lang: string | undefined): boolean => lang !== undefined && SHELL_LANGS.has(lang.toLowerCase())

/** Set by a session page that can run a command in its terminal: shell blocks then get an « Exécuter » button. */
export const RunCommandContext = createContext<((command: string) => void) | null>(null)

const HEADING = ['text-lg', 'text-base', 'text-sm', 'text-sm', 'text-xs', 'text-xs']

/** `tone`: the left border and the label take the kind's colour, so a « Danger » stands out from a « Note ». */
const ALERTS: Record<AlertKind, { label: string; icon: IconName; tone: string }> = {
  note: { label: 'Note', icon: 'info', tone: 'border-l-code-n text-code-n' },
  tip: { label: 'Astuce', icon: 'bulb', tone: 'border-l-accent text-accent' },
  important: { label: 'Important', icon: 'comment', tone: 'border-l-code-s text-code-s' },
  warning: { label: 'Attention', icon: 'alert', tone: 'border-l-code-k text-code-k' },
  caution: { label: 'Danger', icon: 'shield', tone: 'border-l-err text-err' },
}

function Alert({ kind, text }: { kind: AlertKind; text: string }) {
  const { label, icon, tone } = ALERTS[kind]
  return (
    <aside role="note" aria-label={label} data-kind={kind} className={`rounded-card border border-l-[3px] border-line bg-card px-3 py-2 ${tone}`}>
      <p className="mb-0.5 flex items-center gap-1.5 text-xs font-medium">
        <Icon name={icon} size={14} />
        {label}
      </p>
      <div className="text-ink-soft">{renderInline(text)}</div>
    </aside>
  )
}

function Table({ head, align, rows }: { head: string[]; align: Align[]; rows: string[][] }) {
  const cell = (column: number) => ({ textAlign: align[column] })
  return (
    <div className="overflow-x-auto">
      <table className="w-full border-collapse text-left text-sm">
        <thead>
          <tr>
            {head.map((text, column) => (
              <th key={column} style={cell(column)} className="border border-line bg-raised px-2 py-1 font-medium text-ink">
                {renderInline(text)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, rowIndex) => (
            <tr key={rowIndex}>
              {row.map((text, column) => (
                <td key={column} style={cell(column)} className="border border-line px-2 py-1">
                  {renderInline(text)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

/** `// src/a.ts` or `# build.py` on the first line names the block. */
function titleOf(text: string): string | null {
  return /^\s*(?:\/\/|#|--|\/\*)\s*([\w@./\\-]+\.\w+)\s*(?:\*\/)?\s*$/.exec(text.split('\n', 1)[0] ?? '')?.[1] ?? null
}

const HOVER = 'opacity-0 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:opacity-100'

/**
 * A fenced block of a chat answer: language badge, copy (exact text), « Exécuter » on shell blocks with a terminal, syntax colours loaded lazily.
 * Long and finished: a folded artefact card (open, copy, download). Streaming: plain text, no card.
 */
function ChatCode({ text, lang, streaming }: { text: string; lang?: string | undefined; streaming: boolean }) {
  const { copied, copy } = useCopy()
  const [open, setOpen] = useState(false)
  const [tokens, setTokens] = useState<{ text: string; lang: string | undefined; lines: Awaited<ReturnType<typeof highlight>> } | null>(null)
  const run = useContext(RunCommandContext)
  const runnable = run !== null && isShellLang(lang)
  const lineCount = text.split('\n').length
  const artifact = !streaming && (lineCount >= CODE_ARTIFACT_MIN_LINES || text.length >= CODE_ARTIFACT_MIN_CHARS)
  const shown = !artifact || open
  useEffect(() => {
    if (streaming || !shown) return
    let live = true
    void highlight(text, lang).then((lines) => live && setTokens({ text, lang, lines }))
    return () => {
      live = false
    }
  }, [text, lang, streaming, shown])
  const lines = tokens?.text === text && tokens.lang === lang ? tokens.lines : null
  const body = (className: string) => (
    <pre className={`overflow-auto px-3 py-2 font-mono text-[0.8125rem] leading-5 text-ink ${className}`}>
      {lines
        ? lines.map((line, row) => (
            <Fragment key={row}>
              {line.map((token, column) => (
                <span key={column} style={{ color: token.color, fontStyle: (token.fontStyle ?? 0) & 1 ? 'italic' : undefined, fontWeight: (token.fontStyle ?? 0) & 2 ? 700 : undefined }}>
                  {token.content}
                </span>
              ))}
              {row < lines.length - 1 ? '\n' : null}
            </Fragment>
          ))
        : text}
    </pre>
  )
  const copyCode = () => copy(text)
  if (artifact) {
    const file = titleOf(text)
    return (
      <ChatCard
        family="code"
        icon="code"
        title={file ?? (lang ? `Code ${lang}` : 'Bloc de code')}
        meta={`${lang ?? 'texte'} · ${lineCount} lignes`}
        actions={
          <Button aria-expanded={open} variant={open ? 'secondary' : 'soft'} size="sm" onClick={() => setOpen(!open)}>
            {open ? 'Replier' : 'Ouvrir'}
          </Button>
        }
        tools={
          <>
            {runnable ? (
              <Button aria-label="Exécuter dans le terminal" title="Exécuter dans le terminal de la session" variant="icon" className="size-8" onClick={() => run(text)}>
                <Icon name="play" size={16} />
              </Button>
            ) : null}
            <Button aria-label={copied ? 'Code copié' : 'Copier le code'} title="Copier le code" variant="icon" className="size-8" onClick={copyCode}>
              <Icon name={copied ? 'check' : 'copy'} size={16} className={copied ? 'anim-draw' : ''} />
            </Button>
            <Button aria-label="Télécharger le code" title="Télécharger" variant="icon" className="size-8" onClick={() => download(text, file && /\.\w+$/.test(file) && !file.includes(' ') ? (file.split(/[/\\]/).pop() ?? file) : `code.${extensionOf(lang)}`)}>
              <Icon name="download" size={16} />
            </Button>
          </>
        }
      >
        {open ? body(`${CARD_BODY} m-0 max-h-96`) : null}
      </ChatCard>
    )
  }
  return (
    <div className="group rounded-card border border-line bg-card">
      <div className="flex min-h-7 items-center gap-2 px-2 text-xs text-ink-faint">
        {lang ? <span className="rounded-xs border border-line px-1 font-mono text-[0.6875rem]">{lang}</span> : null}
        {streaming ? <span>En cours…</span> : null}
        <span className="ml-auto flex items-center gap-0.5">
          {runnable ? (
            <Button aria-label="Exécuter dans le terminal" title="Exécuter dans le terminal de la session" variant="icon" size="sm" className={`pointer-coarse:size-11 ${HOVER}`} onClick={() => run(text)}>
              <Icon name="play" size={14} />
            </Button>
          ) : null}
          <Button aria-label={copied ? 'Code copié' : 'Copier le code'} title="Copier le code" variant="icon" size="sm" className={`pointer-coarse:size-11 ${HOVER}`} onClick={copyCode}>
            <Icon name={copied ? 'check' : 'copy'} size={14} className={copied ? 'anim-draw' : ''} />
          </Button>
        </span>
      </div>
      {body('border-t border-line')}
    </div>
  )
}

/** A message above the limit: folded behind a card, shown as raw text (never parsed) on demand. */
function LongMessage({ source }: { source: string }) {
  const [open, setOpen] = useState(false)
  const size = source.length.toString().replace(/\B(?=(\d{3})+(?!\d))/g, '\u00a0')
  return (
    <ChatCard
      family="file"
      icon="doc"
      title={`Message long (${size} car.)`}
      meta="Affiché en texte brut, sans mise en forme"
      actions={
        <Button aria-expanded={open} variant={open ? 'secondary' : 'soft'} size="sm" onClick={() => setOpen(!open)}>
          {open ? 'Masquer' : 'Afficher'}
        </Button>
      }
      tools={
        <CopyButton label="Copier le message" text={source} size={16} className="size-8" />
      }
    >
      {open ? <pre className={`${CARD_BODY} m-0 max-h-96 overflow-auto px-3 py-2 text-xs whitespace-pre-wrap text-ink-soft`}>{source}</pre> : null}
    </ChatCard>
  )
}

/** Markdown blocks. `chat`: the denser look of a conversation answer (14/22 text, 14 px headings, tight lists, code blocks). `streaming`: the answer is still arriving, so code stays plain and is never folded. */
export function Markdown({ source, chat = false, streaming = false }: { source: string; chat?: boolean; streaming?: boolean }) {
  const tooLarge = source.length > MARKDOWN_MAX_CHARS
  const blocks = useMemo(() => (tooLarge ? [] : parseMarkdown(source)), [source, tooLarge])
  const unityShown = useMemo(() => new Set(blocks.flatMap((block, index) => (block.type === 'unity' ? [index] : [])).slice(0, MAX_UNITY_DIRECTIVES)), [blocks])
  const viewCards = useMemo(() => viewCardsOf(blocks), [blocks])
  const unityLeft = blocks.filter((block) => block.type === 'unity').length - unityShown.size
  if (tooLarge) return <LongMessage source={source} />
  const withCards = (index: number, node: ReactNode) => (
    <Fragment key={index}>
      {node}
      {viewCards[index]?.map((path) => <LocalViewCard key={path} path={path} />)}
    </Fragment>
  )
  return (
    <div className={chat ? 'flex flex-col gap-3 text-sm leading-[22px] text-ink' : 'space-y-2 text-sm text-ink-soft'}>
      {blocks.map((block, index) => {
        switch (block.type) {
          case 'heading':
            return (
              <p key={index} role="heading" aria-level={block.level} className={`${chat ? 'text-sm' : HEADING[block.level - 1]} ${chat ? 'mt-1' : 'mt-3'} font-semibold text-ink`}>
                {renderInline(block.text)}
              </p>
            )
          case 'math':
            return (
              <div key={index} className="overflow-x-auto py-1 text-center">
                <MathView expr={block.text} display streaming={streaming} />
              </div>
            )
          case 'code':
            if (chat && (block.lang === 'math' || block.lang === 'latex')) {
              return (
                <div key={index} className="overflow-x-auto py-1 text-center">
                  <MathView expr={block.text} display streaming={streaming} />
                </div>
              )
            }
            if (chat && (block.lang === 'mermaid' || block.lang === 'svg')) {
              return <DiagramBlock key={index} kind={block.lang} text={block.text} streaming={streaming} long={block.text.split('\n').length >= CODE_ARTIFACT_MIN_LINES || block.text.length >= CODE_ARTIFACT_MIN_CHARS} />
            }
            return chat ? (
              <ChatCode key={index} text={block.text} lang={block.lang} streaming={streaming} />
            ) : (
              <pre key={index} className="overflow-auto rounded border border-line bg-raised p-2 font-mono text-xs text-ink">
                {block.text}
              </pre>
            )
          case 'list': {
            const Tag = block.ordered ? 'ol' : 'ul'
            return withCards(
              index,
              <Tag className={`${block.ordered ? 'list-decimal' : 'list-disc'} pl-5 marker:text-ink-faint ${chat ? 'flex flex-col gap-1 pl-[18px]' : 'space-y-0.5'}`}>
                {block.items.map((item, itemIndex) => {
                  const task = /^\[([ xX])\]\s+(.*)$/.exec(item)
                  if (!task) return <li key={itemIndex}>{renderInline(item)}</li>
                  const done = task[1] !== ' '
                  return (
                    <li key={itemIndex} className="-ml-5 flex list-none items-baseline gap-2">
                      <input type="checkbox" disabled checked={done} readOnly aria-label={done ? 'Fait' : 'À faire'} className="translate-y-0.5 accent-[var(--color-accent)]" />
                      <span className={done ? 'text-ink-faint line-through' : ''}>{renderInline(task[2] ?? '')}</span>
                    </li>
                  )
                })}
              </Tag>,
            )
          }
          case 'quote':
            return (
              <blockquote key={index} className="border-l-2 border-accent/60 pl-3 text-ink-muted italic">
                {renderInline(block.text)}
              </blockquote>
            )
          case 'media':
            return <MediaLine key={index} path={block.path} text={block.text} />
          case 'embed':
            return <EmbedCard key={index} embed={block.embed} />
          case 'preview':
            return <MediaLine key={index} path={block.file} text={block.file} open />
          case 'card':
            return block.card === 'theme' ? <ThemeCard key={index} /> : <ConnectionsCard key={index} />
          case 'unity':
            return unityShown.has(index) ? <UnityChatCard key={index} unityRef={block.ref} initiallyOpen /> : null
          case 'alert':
            return <Alert key={index} kind={block.kind} text={block.text} />
          case 'table':
            return <Table key={index} head={block.head} align={block.align} rows={block.rows} />
          case 'html':
            return (
              <div key={index} className="whitespace-pre-line">
                {renderInline(block.text)}
              </div>
            )
          default: {
            const paragraph = /<(?:details|pre|hr)[\s>/]/i.test(block.text) ? <div>{renderInline(block.text)}</div> : <p>{renderInline(block.text)}</p>
            return withCards(index, paragraph)
          }
        }
      })}
      {unityLeft > 0 ? <p className="text-xs text-ink-faint">{`${unityLeft} autre${unityLeft > 1 ? 's' : ''} carte${unityLeft > 1 ? 's' : ''} Unity non affichée${unityLeft > 1 ? 's' : ''}`}</p> : null}
      {chat && !streaming ? <UnityAssetCards source={source} blocks={blocks} /> : null}
    </div>
  )
}

/** Under a session's chat message, the Unity assets it cites (`Assets/….prefab`, sprites, clips…), folded, minus those a `::unity` line shows. */
function UnityAssetCards({ source, blocks }: { source: string; blocks: Block[] }) {
  const sessionId = useContext(SessionIdContext)
  const refs = useMemo(() => {
    const shown = new Set(blocks.flatMap((block) => (block.type === 'unity' ? [unityRefKey(block.ref)] : [])))
    return unityRefsOf(source, shown)
  }, [source, blocks])
  if (sessionId === null || refs.length === 0) return null
  return <div className="flex flex-col gap-2">{refs.map((ref) => <UnityChatCard key={unityRefKey(ref)} unityRef={ref} />)}</div>
}
